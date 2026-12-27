# RC-1a — containment primitives, live-range reference, toString / deleteContents / insertNode on them (per-PR plan-memo)

Slice **RC-1a** of the Range contents program (umbrella `docs/plans/2026-11-range-contents-program.md`, landed by #583
`12ea5dce`; "the umbrella"; cited by section and item, not by line). The umbrella's slice RC-1 is two slices since
its erratum of 2026-12-03 (PM 1374): **RC-1a**, this memo, and **RC-1b**, the engine→host error contract, planned in
`docs/plans/2026-12-range-rc1b-engine-error-contract.md` ("the RC-1b memo"). Rev 1 and Rev 2 of this memo called
them Part A and Part B of one file. **Rev 6 (2026-12-27, PM 4088).** DOM owns this plan and the subsequent code PR.
The measured base is `872ca35c0`. This revision carries the split from `range-rc1-plan` at `c44ba7a9f`.
Earlier revision notes and §0.3 describe the historical comparison against `1855906e`. §0.2, §5 and §9
give the current measurements. The RC-1b companion remains a separate proposal.

- PM 1838 is applied in U (§2), the native lookup (§4.4), C4 impact (§4.2.1) and the ignored same-document test (§6).
- PM 1843 Q11 is applied in the Range program's dispatcher coverage and E3 host-error paragraph
  (formerly lines 695–697 and 967). VM P4 §5 C4 (6) and §7 L-6 already carry the reciprocal obligation.

**Names.** "RC-1" without a letter is the umbrella's unsplit slice: its rows, its DoD greps, and the records that
were written before the split and are quoted here. What this plan lands is RC-1a.

**What binds this memo.** The umbrella's §1 row for RC-1a (as its erratum of 2026-12-03 writes it), §5.1 (scope /
files / tests / DoD, written for the unsplit RC-1: its E3 items are RC-1b's), §0.4 rows D1-D5 and D10-D13 with the
green-branch rule, §2 invariants B1-B3 / M1-M3 / L1-L4 / E1-E2 / X1-X2 and their pairs (E3 is RC-1b's; RC-1a uses
its mechanism for two errors whose kinds exist, §2 X × E), §4.2 (`LiveRangeRef`), §4.4, §6 (RC-1 rows and the
citation rule), §7, §8, §9. They are inherited as decisions and referenced, not restated. Later ratified records
change what RC-1a inherits, and this memo implements them as decided (§0.3, §8 *Adopted decisions*): **PM 747 Q-2 /
PM 758 Q-16** (the tree-model umbrella, `docs/plans/2026-11-tree-model-shadow-root-is-a-root-umbrella.md`, #648: RC-1
drops its D13 part), as amended by **PM 1384** (the tree-model slice `tidx` delivers D13 (a), ahead of `ta`); the
landing of **tq** (#670 `398df797`); and the architect ruling `2026-12-02-range-rc1-order-split-null-parent` r3
(adopted in full, **PM 1374**), which fixes RC-1a's order and input handling (Q-1), the split (Q-2) and the home of
the null-parent step (Q-3, RC-1b's). The two umbrella errata the ruling asks for are commits of the same plan PR
(branch `range-rc1-plan`); this memo cites them and restates no row of either umbrella.

**Revision history.** Revs 1–5 at `c44ba7a9f` introduced the split and the input contract
(PM 747 Q-2, 758 Q-16, 1372, 1374 and 1384). Rev 6 refreshed the base and C4 contract.
**Rev 7 (PM 4090)** addresses the four important and three minor findings of the independent review.
See §4.1 for terminal children, §4.2 for immutable reads, §4.3 for mutation order, and §6 for
the observable checks and the prerequisite validity commit.

## §0. Frame, premises, decisions

### §0.1 Frame

RC-1a is the slice in which Range's "nodes in the range" stops being a pre-order walk that breaks at `end_container`
and becomes the spec's definition, computed once, from the boundary points captured before the first mutation. Every
consumer moves in the same PR (toString, deleteContents, `Selection.deleteFromDocument`, extract's interim
enumeration), and the mutating algorithms read and write the **registered** live range at the spec's own steps
through a handle (`LiveRangeRef` (NEW)), so no method goes through snapshot-then-overwrite afterwards.
The other half of the umbrella's RC-1 is its E3: every Range DOMException the VM host decides today is decided by
the engine method and returned as `DomApiError`, and the host only maps. That is RC-1b's, planned in the RC-1b memo.
RC-1a's landing does not complete E3 (§8 *Adopted decisions*).

### §0.2 Premises at `872ca35c0`

Paths are relative to `elidex-dom-api/src` or `elidex-js/src/vm`. The P numbers link the historical audit to
the current code. §5 gives caller counts and §9 gives file sizes.

| Premise | Current evidence and consequence |
|---|---|
| P1 | DOM §5.6 is Range. §5.5 is StaticRange. Use the algorithm anchors in §3. |
| P2–P4 | `range/mutation.rs` lines 17–65 use UTF-16 `DomString` units and a preorder walk for distinct containers. The walk starts at the container, stops on encountering the end container and tests exactly Text in the middle. `contained_top_level_nodes` at 107 applies point comparisons after walking. Both miss children before an Element end offset. `range/mod.rs` at 485 uses the tree-child iterator but still climbs through stored parents. Replace both walks. |
| P5–P7 | Delete and extract still collapse to the old start in the cross-container case. Extract (283 onward) uses owner-aware creation and Text-only guards. Keep owner attribution and the flat fragment until RC-2b. |
| P8–P10 | The three natives call value algorithms at `host/range_proto_mutation.rs` 78, 107, 149. The helper writes four boundary fields at 42–45 and insert writes two at 174–175. `selection.rs` calls delete at 658 and copies four fields at 663–666. Keep the existing selection and direction rules. |
| P11 | §9 includes the new `tests_position.rs` caller population and the larger live registry. |
| P12 | #1388 (`dd4d40c5f`) delivered D-1. The ancestor comparison calls `child_index`, which excludes the shadow root and uses `index_in_parent`. `node_length` uses UTF-16 for CharacterData and `exposed_child_count` for child containers. These count the uncapped exposed sequence. The enumeration takes snapshots of that sequence. |
| P13–P17 | RC-1b owns boundary exception routing and StaticRange. The three host files have 9 / 4 / 1 `dom_exc_` lines. Only the insert error at `range_proto_mutation.rs:156` moves in RC-1a. The other three in that file are stubs. |
| P18 | `elidex-script-session/src/types.rs:211` has HierarchyRequestError and InvalidStateError. The private mapper at `host/dom_bridge.rs:417` handles both. WrongDocumentError and InvalidNodeTypeError remain RC-1b work. |
| P19–P21 | `child_node/mod.rs:213` provides the validity check. `range/mutation.rs:443` still uses local checks and reads the position after insertion. The stubs at 594, 602 and 612 stay out. |
| P22 | `host_data/engine_feature/bind.rs` at 245 and 273 splits borrows for Range and Selection. §4.4 removes the mutation natives' dependency on a long registry borrow. |
| P23 | The production call to `flush_ce_reactions` is now in `host/pending_tasks.rs:374`. Dispatch of a mutation updates the range synchronously. Running the reactions is a later checkpoint. |
| P24–P25 | The selection fixtures are in `selection_tests.rs`. Replace comments on the old delete and extract paths with the actual step order in §4.3. |
| P26 | §8 distinguishes the RC-1a issues from the delivered position work, the RC-1b error fold and RC-2b fragment construction. |
| P27 | #1487 changed the registry value to `RegisteredRange`. Its private boundary state and version are shared with the bridge. `edit` at `range/live.rs:97` is the sole change detector. A second map or an unversioned write would break selectionchange. |

The five umbrella searches in order give 24 lines (1 + 11 + 9 + 3), 13 lines, 3 lines, 1 line and
9 / 4 / 1 lines. The single capped iterator call is the first-child read in the walk being deleted.
Run the literal commands in §5 and §9 again at the code base and at its head.

### §0.3 Premise errors and superseded statements (reported, not edited in the umbrella)

1. **D13 is not RC-1's any more.** Umbrella §1 / §5.1 give RC-1 "exposed child list for every Range index, length
   and walk (D13)" and the closing of `#11-range-compare-points-shadow-index`. The tree-model umbrella (ratified, #648)
   records **PM 747 Q-2**: "the Range contents program's RC-1 lands after `tc`, drops its own D13 part and uses `tc`'s
   accessors", **PM 758 Q-16**: the slot "closes at `tc`", and its §7 edge: "RC-1's plan revision gets a re-review of
   its changed sections before its code". The ledger row agrees ("closed by the tree-model program's `tc`"; "D13 (b)
   (the walk) fixed by tq …; (a) stays tc's"). So `child_index_in_ancestor`, `child_index`, `node_length` and
   `compare_points` are not edited here, the umbrella's third DoD grep is dropped, and its fourth is narrowed (§9).
   The order half of PM 747 Q-2 stands (ruling r3 Q-1 = B) as PM 1384 amends it: RC-1a waits for the tree-model
   slice `tidx`, which is also the slice that now closes the slot (D-1).
2. **What tq already did** (#670). It replaced the two raw child steps of `next_in_preorder_global` with the existing
   exposed ones and rewrote two doc comments. It did **not** delete the function, did not change the walk's shape
   (start at `start_container`, `break` at `end_container`: D1, D2, D4 stand), did not touch the upward step (so a
   walk that starts inside a shadow tree still climbs out of it), and did not touch `child_index_in_ancestor`. It
   added cells that RC-1a must keep green, four of which call the function RC-1a deletes (§6 "Retargeted cells").
   D13 (b) as the umbrella worded it ("the pre-order walk … enters the ShadowRoot of a host inside the range") is
   closed for descent. What remains of it, the upward step, is closed for the **contained set** by RC-1a's top-down
   enumeration (§4.1: no upward step exists in it) and for the boundary comparisons by `tr`.
3. **The `to_string` overshoot is RC-1a's by construction.** The tree-model umbrella registered it as a facet of
   `#11-range-full-impl` (PM 826: an end container that is an ancestor of the start container is never met, so the
   walk runs to the end of the document). It is D2 with the end container above the start; RC-1a's rewrite removes
   the walk, so the facet closes with RC-1a (§8 closure text). The umbrella's D2 wording ("drops text of descendants
   before `end_offset`") describes only the case where the end container is not an ancestor of the start.
4. *(RC-1b's: the StaticRange constructor's comment. RC-1b memo §0.3 item 4.)*
5. **Umbrella §5.1 "the toString native only if its signature changes".** It does not: `Range::to_string(&self,
   &EcsDom)` stays a read on a value (§4.3), so `range_proto.rs` is not touched by RC-1a at all. With D13 gone, RC-1a
   and RC-1b share no production file except `dom_bridge.rs` (one visibility keyword) and two files in which they
   edit disjoint functions (§1). That was the basis of the split.
6. *(RC-1b's: E3's "one PR" reason is circular. RC-1b memo §0.3 item 6.)*
7. *(RC-1b's: two ratified texts name different owners for the null-parent step. RC-1b memo §0.3 item 7; its D-8.)*
8. *(RC-1b's: `#11-selection-api-algorithm-conformance` facet (f), a slot the umbrella did not know. RC-1b memo §0.3
   item 8; its D-7.)*
9. **`CDATASection` has no producer of any kind.** `git grep -n -i 'create_cdata\|createCDATASection' -- crates` → 0
   (control: `git grep -c 'CdataSection' -- crates/core/elidex-ecs/src/components.rs` → 3). The umbrella's D3
   "Rust-constructed" needs the test to write the `NodeKind` component itself (§6 A3).

### §0.4 Decisions (this PR)

Basis rungs are CLAUDE.md's 根拠の順位: (1) spec, (2) the design principles, (3) measured evidence. A fourth source
appears below and is not a rung: a **ratified record** (the umbrella, a PM ruling), which this memo follows and does
not re-decide.

- **D-1 (D13 (a) is not RC-1's to fix, and RC-1a depends on it; ratified records: PM 747 Q-2, PM 758 Q-16, ruling
  r3 Q-1 = B / PM 1374).** §0.3 item 1. RC-1a does not fix the boundary-point index of a shadow host. It **depends**
  on it. The enumeration (§4.1) has an input contract: the two boundary points are ordered, start ≤ end, in the same
  child list the enumeration reads. The setters' comparison is what keeps that contract, and at `1855906e` it does
  not keep it on a shadow host: with host `h` whose stored children are [shadow root, `a`, `b`],
  `r.setStart(h, 1); r.collapse(true); r.setEnd(a, 0)` leaves `(h, 1)`-`(a, 0)`, because `set_end_to_boundary`
  (`range/boundary.rs:60-70`) moves the start only when `compare_points(a, 0, h, 1) < 0`, and
  `child_index_in_ancestor` (`range/mod.rs:535-556`) gives `a` its raw index 1, so `1 < 1` is false. In the exposed
  list `a` is child 0 and the start lies after the end. Rev 1's enumeration, given that range, takes the lower bound
  1 and the upper bound 0 (a panic on `list[1..0]`); today's walk returns a wrong result and does not panic.
  - **Order edge: D13 (a) (the three derivations) → RC-1a.** RC-1a's code lands after the tree-model program has
    delivered this state: Range's three position / length derivations — `child_index_in_ancestor` (the comparison),
    `child_index`, `node_length` (`range/mod.rs`) — count over one and the same uncapped exposed child list
    (`EcsDom::child_list_uncapped`). All three, not the comparison alone: with only the comparison changed, the offset
    `setStartBefore` computes for a late child (`child_index`, capped; `.unwrap_or(0)` past the cap,
    `range/mod.rs:467-471`) and the end `selectNodeContents` writes (`node_length`, `children_iter().count()`, capped
    at 10,000, `:482-490`) disagree with the list the comparison reads.
  - **The slice that delivers it is `tidx` (PM 1384, 2026-12-03, amending PM 747 Q-2's "after `tc`").** A new
    slice of the tree-model program, ordered before `ta`: the three derivations count over
    `EcsDom::child_list_uncapped`, inside `range/mod.rs`, with no new accessor; it closes
    `#11-range-compare-points-shadow-index`; `tc` later renames those reads, as it renamed tq's (PM 820). So the edge
    is **`tidx` → RC-1a**. The `tidx` per-PR plan is written on branch `tree-model-tidx-plan`, not here, and this memo
    reads the same whatever that plan's internals are: §9 item 0 checks the delivered state at RC-1a's base.
  - The prerequisite does not make the contract hold for every input (D-11); what is left is RC-1a's own.
- **D-2 (the enumeration is top-down and reads no boundary-point comparison; rung 1, then rung 2).** "Contained" is
  defined on positions (DOM §5.6 `#contained`), and the spec's own note states the equivalent child-level fact: with
  the start node an ancestor of the end node, "a child will be contained if and only if it precedes the partially
  contained child", and the opposite for the end side (`webref body dom contained`). RC-1a computes the partition of
  the common ancestor's tree children by index (§4.1), and recurses into the partially contained children as
  *extract* steps 17 / 20 do. Lens: *One issue, one way* selects it (RC-2b's contents algorithm needs exactly this
  partition, so the enumeration and the algorithm share one function); *Security by structure* selects it (the root
  clause holds because the walk only descends through tree children from a node of the range's tree, not because a
  filter rejects what an upward step reached); the alternative, a pre-order walk bounded by the end boundary point
  with `compare_points` as the membership test (umbrella B1's wording "a tree walk may bound the search"), is
  rejected because it repeats a tree-order comparison for every candidate and cannot reuse RC-2b's
  child partition. #1437 removed the historical sibling cutoff. The dependency on the setters' input
  order still holds (D-1, D-11).
- **D-3 (child-side reads of the new code; ratified record: umbrella B3, then rung 2).** The new code reads a
  parent's tree children through `EcsDom::child_list_uncapped` and takes an index as the position in that same list
  (the existing `insert_node` precedent, `mutation.rs:580–585`). It adds no accessor. `child_index` and `node_length`
  are not edited by RC-1a (the prerequisite's, D-1) and are not called by the enumeration at all (D-11 (i)). `tc`
  renames RC-1a's `child_list_uncapped` calls with the rest of the child side, as it renames tq's.
- **D-4 (`LiveRangeRef`; ratified record: umbrella §4.2; re-checked).** Kept. The re-check: an existing accessor
  already yields `&mut EcsDom` with `&mut LiveRangeRegistry` (P22), so `(registry, id, dom)` would need no new type.
  It is not chosen: the registry's reads take `&mut self` and run `finalize_pending` over every range, the algorithm
  would hold a registry borrow across mutations that re-enter the same mutex through the bridge, and the Range
  natives would need a second `unsafe` two-way split. A handle that locks per call makes L4 a property of the type.
- **D-5 (no records-plus-error carrier in RC-1a; rung 2, *設計優先*: no type without a consumer).** Umbrella E3's
  "`DomApiError` plus the records produced before the error" has no instance in RC-1a: `insert_node`'s only errors are
  steps 1 and 6, both before any mutation (E1); deleteContents has no error; extract's one error in RC-1a is D-11's refusal, raised
  before any mutation with zero records. `insert_node` returns
  `Result<Vec<MutationRecord>, DomApiError>`; the carrier arrives with its first consumer, surroundContents (RC-3).
- **D-6 (`Range`'s value mutators are deleted; rung 2, *One issue, one way*).** `Range::delete_contents(&mut self)`,
  `Range::extract_contents(&mut self)` and `Range::insert_node(&self)` go; the algorithms exist only on
  `LiveRangeRef`. A value range has no bridge, so an algorithm run on one cannot be the spec's (L1). Callers: 4
  production (`selection.rs:658`, `range_proto_mutation.rs:78`, `:107`, `:149`) and 28 test call sites
  (`range/tests.rs` 15, `range/tests_position.rs` 12, `creation_owner_tests.rs` 1; `git grep -c -E '\.(delete_contents|extract_contents|insert_node)\('
  -- crates`, verified 2026-12-27), which register their range first (§6).
- **D-7, D-8 (RC-1b's).** The `SelectionError` fold with facet (f) of `#11-selection-api-algorithm-conformance`
  (D-7), and the move of the null-parent step into the engine (D-8; ruling r3 Q-3 = A), are decisions of the RC-1b
  memo's §0.4, under the same numbers. RC-1a takes neither.
- **D-9.** #844 (`3f54e2862`) removed the unused removal helper. Keep the snapshot-based bridge.
- **D-10 (CDATASection is a Text node wherever RC-1a writes a Text test; rung 1).** `CDATASection : Text` (DOM
  §4.11, `webref heading dom 4.11` = Interface Text). The stringifier's steps 2-5 and *insert* steps 1, 3 and 7 say
  "Text node", so RC-1a's one predicate `is_text_node` (NEW) is `NodeKind::Text | NodeKind::CdataSection`. This closes
  the CDATASection facet of `#11-range-insert-node-validity` (PM 1319) with D10 / D11. Extract's interim guards stay
  `NodeKind::Text` (D7 is RC-2b's).
- **D-11 (the enumeration checks its input before the first write and reads every number off one list; ratified
  record: ruling r3, "RC-1a 自身の条件" (i)-(iii)).** This is RC-1a's own requirement, not a compensation for D13 (a):
  the input can still be malformed. Raw Rust callers can provide reversed offsets. A removal snapshot
  truncated by the per-parent child iterator can omit a descendant holding a boundary. The result can
  straddle two trees. §8 distinguishes that risk from the two sibling cutoffs already removed.
  - **(i) One index space.** Inside the enumeration a length is `list.len()`, an index is a position in `list`, and
    a spine child is an element of `list`, where `list` is the `child_list_uncapped` result in hand for that level.
    `containment.rs` calls none of `node_length`, `child_index`, `child_index_in_ancestor`, `children_iter` (§9 item
    5a). The case this excludes: `P` has 10,003 children, the start is inside the 10,002nd (index 10,001 in the
    uncapped list), the end is just after `P` in `P`'s parent. `P` is the first partially contained child, and its
    part of the range is "after index 10,001, up to `P`'s length". With that length taken from a capped
    `node_length` (10,000 at `1855906e`) the slice is `list[10_002..10_000]`: the enumeration inverts correctly
    ordered input by itself. With `list.len()` as the upper end a lower level cannot invert (an index is always
    below the length of the list it was found in). This holds by construction and does not depend on what the
    prerequisite does to `node_length`.
  - **(ii) Refusal before the first write.** `resolve` (NEW, §4.1) is the only constructor of `Resolved` (NEW), and
    every enumerating function takes `&Resolved`; a consumer cannot enumerate input that was not checked. `resolve`
    returns `None` for boundaries in different trees, for a spine that does not hold, and for inverted boundaries.
    On `None` the consumer creates no characters, no nodes and no mutation records, mutates nothing, writes no
    boundary, and does not panic. It never swaps the two ends (the set removed would be one the script did not
    select). It never treats only the inverted slice as empty and then goes on to the partially contained children
    (their CharacterData splices and sub-slices would still run on a range that has no defined contents).
  - **(iii)** One cell per case (§6 A14-A17) and one mutant per check (§7 M10-M14).
  - **What script sees on refusal (rung 1 is silent: the spec has no live range in this state; then the ruling's
    text; then rung 2).** `toString()` returns `""`; `deleteContents()` and `deleteFromDocument()` do nothing.
    `extractContents()` must return a node and, by (ii), may create none, so the engine returns `DomApiError`
    (`InvalidStateError`, the kind and its mapper arm exist) and the host maps it. That exception is
    elidex-defined, not the spec's, and its comment says so. Lens: the ruling's "no nodes" rejects returning an
    empty fragment; *Layering mandate* selects an engine-returned error over a host test of the boundaries;
    *Security by structure* is met by either (the refusal is in the return type). No principle selects the empty
    fragment. The ruling fixes (ii) but does not state this script-visible result, so it is listed for plan-review
    (§8).

## §1. Shape and verdict

**Edge-dense**; a terminal unit under the approved umbrella once this plan passes `/elidex-plan-review` (CLAUDE.md
"Edge-dense work", base case).

**Remaining scope after tq / #836 / #838 / tsel / C0b.**

| Umbrella RC-1 item | Status at `872ca35c0` | In this plan |
|---|---|---|
| `range/containment.rs` (NEW): contained, partially contained, common ancestor, child partition, iteration, newNode / newOffset | none exists | RC-1a |
| Exposed child list for `child_index_in_ancestor` / `child_index` / `node_length` (D13 (a)) | landed in #1388 | **out**; the tree-model program's, and RC-1a's prerequisite (D-1) |
| B1 enumeration replaces the raw walk (D13 (b)) | tq took the two exposed steps; the walk and its `break` remain | RC-1a (the walk is deleted) |
| `LiveRangeRef`; toString (D1-D3); deleteContents (D4, D5); extract's interim enumeration and boundary (D4, D5 extract halves); `Selection.deleteFromDocument` (D5); insertNode steps 1, 6, 13 (D10-D12) | none done | RC-1a |
| `RangePointError` fold; two `DomApiErrorKind` variants and arms; the host-side decisions of `range_proto.rs`; the StaticRange doctype check | none done; #836 fixed the arms the fold builds on | RC-1b |
| insertNode's host-decided HierarchyRequestError (`range_proto_mutation.rs:149–158`) | not done | RC-1a (the engine returns it; the kind and its arm exist) |
| `SelectionError` fold (umbrella: optional) | not done | RC-1b (D-7 of its memo) |

**One PR became two (adopted: ruling r3 Q-2, PM 1374).** The umbrella had one PR. Re-grounding showed two separable
parts. RC-1a edits `range/mutation.rs`, `range/mod.rs`, `range/live.rs`, `range/containment.rs` (NEW),
`selection.rs` (one function), `range_proto_mutation.rs`, `dom_selection_mutation.rs` (one call), `dom_bridge.rs` (one
visibility keyword). RC-1b edits `range/boundary.rs`, `selection.rs` (the setters and the error type), `types.rs`,
`dom_bridge.rs`, `range_proto.rs`, `static_range_proto.rs`, `dom_selection_proto.rs`, `dom_selection_mutation.rs`,
`lib.rs`. They meet in `selection.rs` (disjoint functions), `dom_selection_mutation.rs` (disjoint functions) and
`dom_bridge.rs` (the mapper: RC-1a makes it visible to the Range natives, RC-1b adds two arms). Each part has three
or more intersecting axes of its own, and no pair joins an RC-1a axis to an RC-1b axis except X × E (§2 here; §2 of
the RC-1b memo). The lens Rev 1 put to the PM is the reason on record: the Edge-dense rule selects the split (two
edge matrices that do not intersect are two reviews); *One issue, one way* is indifferent (containment and the error
contract are two issues, and neither slice leaves a strangler inside its own issue: after RC-1a no method snapshots;
after RC-1b no host decides); *Ideal over pragmatic* is indifferent (the same end state). The ruling passed the
split with two conditions, both written into the umbrella by its erratum; the edges, and what RC-1a's landing does
not complete, are in §8 *Adopted decisions*. Each slice is a plan-reviewed terminal unit of its own.

Not in RC-1a: E3 and the rest of RC-1b (its memo); D13 (a) (the tree-model program's `tidx`; RC-1a lands after it,
D-1); the boundary comparisons' climbs (`tr`); D6, D7, D9 and the contents algorithm (RC-2b);
facets (a)-(e) of `#11-selection-api-algorithm-conformance`; `#11-range-interface-prototype-chain`;
`#11-range-public-adjust-for-removal-dead-and-divergent` (D-9); the shadow-root-as-node refusal in the session's
`apply_*` (tree-model `ta` / `ts`); the wide-sibling event index (`#11-live-range-bridge-wide-sibling-index`).

## §2. Coupled invariants

Axes: **B** containment and enumeration (umbrella B1-B3), **M** record path and order (M1-M3), **L** the
live range (L1-L4), **V** validity and throw-before-mutate (E1), **R** `[CEReactions]` enqueue points (E2), **H** the
shadow host (tq's declared change; D-2), **I** the input contract (D-1, D-11), **U** the bound-host and registration gates, **X** layering.
RC-1b's axes, **E** the error contract (E3) and **O** error precedence, are in the RC-1b memo's §2. E appears below
in one pair, X × E, which is the only pair that joins an axis of this memo to an axis of that one.

- **B (one partition)**: the common ancestor's tree children are split by index into *before*, *first partially
  contained*, *contained*, *last partially contained*, *after*; every "nodes in the range" set derives from that
  partition and its recursion (§4.1). No consumer walks on its own.
- **M**: extract moves a contained root with `apply_append_child`. Range insertion explicitly removes
  a parented node at step 9 and inserts at step 12. Commit both sets of records once in that order.
  Ordinary moves keep their existing session behavior. Text splices use `apply_replace_data`.
- **L**: the originals are read once (the spec's "let original… be" step); the range is written at deleteContents
  step 8, *extract* step 15 and *insert* step 13; between those only the bridge moves it. The mutex is never held
  across a mutation.
- **V**: *insert* step 1, then step 6 (*ensure pre-insert validity*), then elidex's own refusal of a ShadowRoot
  `node`, all before step 7's split.
- **R**: reactions are enqueued by the mutation-event leg at the step whose mutation fires them; RC-1a adds no
  enqueue and no drain.
- **H**: no RC-1a algorithm reaches a shadow root or a shadow tree through its host, and the result on a host does
  not depend on where the shadow root sits in the host's stored child list.
- **I**: the enumeration is defined on boundaries that are in one tree, joined to their common ancestor through
  tree-children lists, and ordered in those lists. The prerequisite (D-1) makes the setters produce such boundaries
  wherever the engine-wide caps do not interfere; for everything else `resolve` refuses before the first write
  (D-11).
- **E** (RC-1b's axis; stated here for X × E): an engine method that can throw returns `DomApiError`; the host maps
  through the one mapper.
- **U**: a Range whose `live_range_registry.range_ref(id)` lookup returns `None` throws the VM-defined detached InvalidStateError before any engine call.
- **X**: `vm/host/` holds brand checks, argument conversion, the handle lookup, the mapper call, the record commit
  and wrapper creation.

Pairs (one line each; pairs not listed do not interact):

| Pair | Intersection |
|---|---|
| B × M | *nodesToRemove* is produced in tree order with nested nodes omitted, so deleteContents emits one removal record per top-level node, in tree order; extract's interim body moves the same list in the same order (one move record pair per node) |
| B × L | the partition, *nodesToRemove* and (newNode, newOffset) are all computed from the originals before step 8's write and before the first mutation; nothing is recomputed against the tree being mutated |
| B × H | the partition reads tree children by index, so a host's light children are selected by the index script sees (`childNodes`), whether the shadow root is stored before or after them; the recursion never descends into a shadow root; `compare_points` is not consulted by the enumeration, and that the boundaries it is given are ordered in this same list is the input contract (I) |
| I × B | the partition exists only on a `Resolved`: the top level's `lo ≤ hi` is checked by `resolve`, and a lower level cannot invert because its length and its index come from one list (D-11 (i)) |
| I × M | a refusal precedes the first `apply_*`: zero records, and the host commits an empty list |
| I × L | a refusal precedes the step-8 / step-15 write: the registered range is left exactly as it was (not collapsed, not repaired) |
| I × H | a boundary pair that straddles a shadow root has no spine through tree-children lists and is refused; after the prerequisite the setters on a host no longer produce an inverted pair (A8 (iii)) |
| I × X | the order, spine and tree checks are the engine's (`resolve`); extract's refusal is a `DomApiError` through the one mapper, and the host tests no boundary |
| B × V | *insert* computes referenceNode from the tree-children list at the start offset (step 4), the same list B reads; a start offset past the list gives null, not a stale child |
| M × L | step 8's write lands before steps 9-11's mutations, so each primitive's hook moves the registered range exactly as the spec's live-range rules move it; a removal at index = newOffset leaves the boundary where it is (the rule moves offsets greater than the index) |
| M × R | each `apply_remove_child` of a connected custom element enqueues its `Disconnected` at step 10's position, in tree order; *insert*'s move enqueues `Disconnected` then `Connected` for the moved node at steps 9 / 12. No reorder against today |
| M × V | every error of *insert* is raised with zero records and an untouched tree; the host commits an empty list and throws |
| L × V | on an *insert* error the registered range is unchanged (step 13 is not reached; no split fired a hook) |
| L × R | the range write is a map write under the ranges mutex: it fires no event and enqueues nothing |
| L × U | the handle is obtained after the unbound gate; a registry entry cannot disappear inside a native, so a `None` read inside an algorithm is unreachable (a `debug_assert!`, then a no-op return) |
| H × L | Mutations whose parent is a shadow root do dispatch. A range rooted there can select and remove its own children and adjust another range. A light-tree range never enters through the host. |
| X × E | the engine returns the error; the host calls `dom_api_error_to_vm_error` and nothing else. RC-1a needs this for two errors whose arms exist (insertNode's HierarchyRequestError; extract's refusal, D-11); RC-1b for the rest |
| X × L | the host reads the handle from HostData's `live_range_registry` field and passes it with `host.dom()`; it never writes a boundary |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §5.6 Interface Range | *contained*; *partially contained*; get the common ancestor steps 1-3 | start node is an inclusive ancestor of end node / end of start / neither; same node; input outside the contract (different trees / no spine / inverted: refused, D-11) | `range/containment.rs` (NEW): `resolve`, `contained_roots`, `common_ancestor` | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | stringification behavior steps 2-5 | same Text node / Text start / contained Text nodes / Text end; CDATASection as Text | `Range::to_string` (`range/mutation.rs`) | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | `deleteContents()` steps 1-11 | collapsed / same CharacterData / start inclusive ancestor of end (step 6) / otherwise (step 7) | `LiveRangeRef` `delete_contents` (`range/mutation.rs`); `SelectionState::delete_from_document` | ✓ | yes |
| WHATWG DOM §5.6 Interface Range | *extract* steps 3, 10, 12-15, 18 | the enumeration and the final boundary only | `LiveRangeRef` `extract_contents`, interim body | ✗ (steps 4 for Comment, 11, 16-17, 19-20: D6, D7, D9, RC-2b) | yes |
| WHATWG DOM §5.6 Interface Range | *insert a node into a live range* steps 1-13 | step 1: PI or Comment start / parentless Text / start is node; Text start / other; fragment / single; node is referenceNode; step 13 collapsed after step 12 | `LiveRangeRef` `insert_node` | ✓ (ProcessingInstruction start: no producer; the arm is written, not reached) | yes |
| WHATWG DOM §5.2 Boundary points | position of a boundary point | not read by the enumeration (D-2) | `compare_points` (`range/mod.rs`), not edited by RC-1a | ✗ (the host index of step 4.3 is D13 (a): the prerequisite's, D-1) | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | ensure pre-insert validity steps 1-11; *remove*; *pre-insert* | per-step rejection | `ensure_pre_insertion_validity` (`child_node/mod.rs`), called by *insert* step 6; `apply_remove_child`, `apply_insert_before`, `apply_append_child` unchanged | ✓ | yes |
| WHATWG DOM §4.10 Interface CharacterData | *replace data* (and its live-range steps) | Text / Comment / CDATASection boundaries | `apply_replace_data`, unchanged; the bridge performs the range steps | ✓ | yes |
| WHATWG DOM §4.11 Interface Text | split a Text node steps 1-9 | *insert* step 7 | `split_text_at_offset`, unchanged | ✓ | yes |
| WHATWG DOM §4.2 Node tree | *length* of a node | CharacterData / other | `node_length`, not edited by RC-1a (the prerequisite's, D-1); the enumeration takes a length as `list.len()` (D-11 (i)) | ✗ (not RC-1a's) | yes |
| WHATWG DOM §1.1 Trees | *index*; *inclusive ancestor*; *tree order*; *root* | — | index = position in the tree-children list (D-3); the climbs read the stored parent (`ta` / `tr`) | ✗ (climbs: tree-model program) | no |
| SELECTION API §3 Selection interface | `deleteFromDocument()` | empty / not both in the document tree / otherwise | `SelectionState::delete_from_document` on `LiveRangeRef` | ✓ | yes |

Numbers and titles (`.claude/tools/webref`, 2026-12-02; re-run 2026-12-03): `heading dom 5.6` Interface Range,
`5.2` Boundary points, `4.2.3` Mutation algorithms, `4.10` Interface CharacterData, `4.11` Interface Text, `4.2` Node
tree, `1.1` Trees; `heading selection-api 3` Selection interface (and, for P1, `5.5` Interface StaticRange, `5.4`
Interface NodeRange).
Dfns: `dfn dom contained`, `'partially contained'`, `'get the common ancestor'` (§5.6); `length` (for=Node, §4.2);
`index`, `'tree order'`, `'inclusive ancestor'`, `root` (§1.1); `'replace data'` (§4.10); `'split a Text node'`
(§4.11); `'ensure pre-insert validity'`, `'pre-insert'`, `remove` (§4.2.3). Prose: `body dom contained`,
`dom-range-stringifier` (steps 1-6), `dom-range-deletecontents` (steps 1-11; the same output carries *extract* steps
1-21 and *insert* steps 1-13), `concept-range-insert`, `get-the-common-ancestor`, `concept-range-bp-position`,
`concept-node-ensure-pre-insertion-validity`, `concept-text-split`. IDL: `idl dom Range` (`[CEReactions]` on
`deleteContents`, `insertNode`), `idl selection-api Selection` (`[CEReactions]` on `deleteFromDocument`). The
Selection API step text is not reachable through `webref body` (the tq memo records the limit); the row's branches
are the engine's doc comment (`selection.rs:629–632`), which tsel wrote from the cached source. The setters'
and comparisons' anchors (`concept-range-bp-set` and the three `dom-range-compare…` / `…ispointinrange` ones) are
the RC-1b memo's.
`coverage-map dom 5.6 dom 5.2 dom 4.2.3 dom 4.10 dom 4.11 dom 4.2 dom 1.1 selection-api 3` → spec = 2, 8
sections, "ok → single PR scope". **Breadth: K = 2, M = 12.**

Rev 6 preflight checks 12 rows across two specifications. The preflight label table
omits Selection API. Verify that row separately with `webref heading selection-api 3`
and the Selection IDL. For inherent methods, search the implementation for the function
definition. The common ancestor method is at `range/mod.rs:117` and the versioned
edit method at `range/live.rs:97`.

Two step numbers moved since the umbrella and are cited as today's: *extract*'s CharacterData and partial-child
branches are steps 16 / 17 and 19 / 20, and *ensure pre-insert validity* takes a fourth argument (*childrenToExclude*;
*insert* step 6 passes « »). Code comments cite *insert*, *extract* and deleteContents steps by number where `webref
body` shows them and name the algorithm in the same comment.

### §3.1 User-input touch audit

All inputs are script-controlled: the boundary points, the tree shape, the `node` argument. Natives whose output
changes : `Range.prototype.toString` and `Selection.prototype.toString` (D1-D3, the overshoot);
`deleteContents`, `extractContents`, `Selection.prototype.deleteFromDocument` (D4, D5); `insertNode` (D10-D12). Each
change moves the result to the spec's; none widens what a script can reach. Two reduce exposure: toString no longer
appends text outside the range (the overshoot could append every later Text node of the document, and, for a range
inside a shadow tree, text outside that tree), and insertNode no longer builds trees the mutation algorithms forbid (a
child of a Comment, a doctype inside an element).

## §4. Mechanism

### §4.1 Containment (`elidex-dom-api`, `range/containment.rs` (NEW))

Full paths of the two new files: `crates/dom/elidex-dom-api/src/range/containment.rs` (NEW) and
`crates/dom/elidex-dom-api/src/range/tests_contents.rs` (NEW).

```rust
/// The four values a Range algorithm captures before it mutates (its "original…" step).
pub(crate) struct Bounds { pub start: (Entity, usize), pub end: (Entity, usize) }

pub(crate) struct ChildPartition {
    pub first_partial: Option<Entity>,   // extract step 7
    pub contained: Vec<Entity>,          // extract step 10, tree order
    pub last_partial: Option<Entity>,    // extract step 9
}

/// Only the fully contained roots survive resolution, in tree order.
pub(crate) struct Resolved {
    pub bounds: Bounds, // CharacterData endpoints are UTF-16 positions, separate from child indices
    pub common_ancestor: Entity,
    pub partition: ChildPartition,
    pub roots: Vec<Entity>,
    pub collapse: (Entity, usize),
}
```

`Resolved` (NEW) and `resolve` (NEW) enforce D-11. The section is in two parts: what the
enumeration **is** for input that satisfies the contract, and what happens for input that does not. The first part
is the spec's definition; the second is elidex's, because the spec has no live range in those states.

**The input contract.** (c1) the start node and the end node have a common inclusive ancestor (one tree); (c2) each
boundary node is reached from the common ancestor by going down through tree-children lists (`child_list_uncapped`):
at every level the next node of the spine is an element of its parent's list; (c3) the start is not after the end in
those lists: for one node, start offset ≤ end offset; otherwise `lo ≤ hi` at the common ancestor, with `lo` and `hi`
as defined below, before any clamping.

**Part 1 — for input that satisfies the contract (the partition).**

- `common_ancestor(&Bounds, &EcsDom) -> Option<Entity>` — get the common ancestor steps 1-3; `None` when the two
  climbs share no node. Today's body (`common_ancestor_container`, `range/mod.rs:117`) moves here. The
  `Range` method stays as the public, total entry (it keeps today's fallback, the end node's root, for a pair with no
  common ancestor), so its two callers (`range_proto.rs:446`, and tests) are unchanged.
- For a common CharacterData container check offset order before clamping against its data length.
  Store the two code-unit offsets in bounds. The collapse point is the clamped start. The partition and roots are empty, with no child slice.
  For a common child container, slice once. Do not add the same terminal interval twice.
- The partition of the common ancestor's children — with `list = child_list_uncapped(common_ancestor)`:
  `first_partial` is the element of `list` that is an inclusive ancestor of the start node, when the start node is not
  the common ancestor; `last_partial` likewise for the end node. `lo` is the start offset when the start node is the
  common ancestor, else `index(first_partial) + 1`; `hi` is the end offset when the end node is the common ancestor,
  else `index(last_partial)`. Reject inverted bounds first, then clamp both to the list length before slicing. This is the spec's own statement of which children are
  contained (`webref body dom contained`, the last two bullets), and it is *extract* / *clone the contents* steps 7,
  9, 10 as written. It is computed by `partition_children` (NEW), a private step of `resolve`.
- The lower levels (a spine's top level is the common ancestor's, whose slice is the partition above) — down the
  start spine each further level contributes `list[index + 1 .. list.len()]`, and the start node
  itself, when it is not a CharacterData node, contributes `list[min(start offset, list.len()) .. list.len()]`; down the end spine each
  further level contributes `list[0 .. index]`, and the end node itself, when it is not a CharacterData node,
  `list[0 .. min(end offset, list.len())]`. These are the sub-ranges of *extract* steps 16 / 17.3 and 19 / 20.3
  (`(start, (first_partial, length))` and `((last_partial, 0), end)`), with the length read as `list.len()` (D-11
  (i)). Each lower slice has one end fixed at `0` or at `list.len()`, so it cannot invert.
- During `resolve` validate the paths and materialize the roots of deleteContents step 4.
  From the start terminal upward, append the terminal suffix first and then the following siblings
  at each level below the common ancestor. Append the common partition’s contained children.
  On the end path append preceding siblings top down, then the terminal prefix. A CharacterData
  terminal contributes no children. An endpoint at the common ancestor is covered by the common
  partition alone. Compute the collapse point while the common list is available. Drop each temporary
  sibling list as soon as its interval and position have been consumed. A failed check drops the
  entire local result. `contained_roots(&Resolved) -> &[Entity]` just borrows `roots`.
- `contained_text_nodes(&Resolved, &EcsDom) -> Vec<Entity>` — stringifier step 4: for each root of
  `contained_roots`, its inclusive descendants in tree order through tree children, kept when `is_text_node` (D-10).
  "The descendants of a contained node are contained" (`body dom contained`) is why no further test is needed.
- `boundary_after_removal(&Resolved) -> (Entity, usize)` — deleteContents steps 5-7 = *extract* steps 12-14: the
  start itself when the start node is an inclusive ancestor of the end node; otherwise `(parent, index + 1)` of the
  top level of the start spine (the level whose parent is the common ancestor: the first ancestor of the start node
  whose parent is an inclusive ancestor of the end node). Return the cached `collapse` point computed from that uncapped list.
- `is_text_node(Entity, &EcsDom) -> bool` (D-10).

**Part 2 — for input outside the contract (`resolve`).**

`resolve(Bounds, &EcsDom) -> Option<Resolved>` is the only constructor of `Resolved`. It reads the tree and writes
nothing. In this order:

1. *Different trees* (c1 fails): `common_ancestor` is `None` → `None`.
2. *A spine does not hold* (c2 fails): going down from the common ancestor to a boundary node, some node of the path
   is not an element of its parent's `child_list_uncapped` → `None`. The reachable instance today is a pair that
   straddles a shadow root: the stored parent of a shadow root is its host, so the climbs find a common ancestor, but
   the shadow root is not a tree child of the host. (After `ta` / `tr` such a pair has no common ancestor and falls
   under 1.)
3. *Inverted* (c3 fails): for one node, start offset > end offset; otherwise `lo > hi` at the common ancestor →
   `None`. Because `lo` and `hi` are the two boundaries' positions in one list, this is the order of the two boundary
   points in the list the enumeration reads; `compare_points` is not consulted.

An offset greater than its node's length is not a fourth case. Where it makes `lo > hi` it is case 3. Otherwise it
is clamped to `list.len()` (child offsets) or to the data's length (CharacterData offsets, in UTF-16 units); a clamp is monotone and cannot turn an ordered pair into an inverted one.

What a consumer does with `None` is fixed by D-11 (ii) and written per algorithm in §4.3: nothing is created,
nothing is mutated, no boundary is written, the two ends are never swapped, and no partial-child handling runs. No
caller can skip the check, because no enumerating function accepts a `Bounds`.

`next_in_preorder_global` and `contained_top_level_nodes` are deleted. The climbs (`get_parent`,
`is_ancestor_or_self`) are the stored-parent relation every Range climb reads today; `ta` re-types and `tr` flips
them with the rest of `range/`.

**The shadow host (C-1; Rev 2: no declared behaviour change remains).** Rev 1 declared one: on a host whose shadow
root is stored before its light children, the old filter read `compare_points` (off by one there) and the partition
would not. At RC-1a's base the prerequisite (D-1) has made `compare_points` count the exposed list, so the old filter
and the partition select the same children of a host, and what RC-1a changes for a range over a host is D4 alone. The
same-container case and the cross-container case are pinned (§6 A8 (i), (ii)); the ruling's setter sequence is the
regression cell that the prerequisite is in place (A8 (iii)). The comparison APIs (`comparePoint`, `isPointInRange`,
`intersectsNode`, `compareBoundaryPoints`, the setters' collapse tests) are the prerequisite's subject, not RC-1a's.

### §4.2 The live-range reference (`range/live.rs`)

```rust
#[derive(Clone)]
pub struct LiveRangeRef { ranges: Arc<Mutex<HashMap<RangeId, RegisteredRange>>>, id: RangeId }
```

- `LiveRangeRegistry::range_ref(&self, id) -> Option<LiveRangeRef>`: `None` when `id` is not registered.
- `LiveRangeRef::read(&self, &EcsDom) -> Option<Range>` copies the entry via `get` under
  the lock, unlocks and applies the dangling-boundary rule only to that copy. Share the per-value
  repair helper with `finalize_pending`. Only that existing pass repairs the registered row.
  No preflight read calls `edit`, `with_range` or `with_range_mut`. The existing Selection gate
  may finalize all entries before it calls the engine. Measure refusal from the gate's output state.
- `LiveRangeRef::set_start_and_end(&self, node, offset)` (deleteContents step 8, *extract* step 15) and
  `LiveRangeRef::set_end(&self, node, offset)` (*insert* step 13). Each locks for the write only.

Use the registered entry’s `edit` method for algorithm writes and for repairs by `finalize_pending` only. Never hold the guard across a DOM operation. The handle is local to
one synchronous invocation. Keep the bridge and the existing GC traversal on the same storage.

If both endpoints name the same destroyed Text and its owner document is also gone, the existing fallback retains that ID at offset zero and extract still creates an empty fragment.

#### §4.2.1 C4 への影響 (VM P4)

The new `range_ref(id)` lookup and handle do not change ownership of a registration. Unbind currently
clears registrations. C4 will keep the dispatcher and the registry for the World lifetime and apply
the same lookup to retained IDs. A released ID still fails U. No handle is cached in a JS wrapper.
C4 must preserve the shared map, prune rules and versioned writes when it changes the binding lifetime.
Check an associated selection after a real boundary change and after an equal write. Only the first
advances its observed version and requests a coalesced notification. Leave delivery policy to #1487 and C4.

### §4.3 The algorithms (`range/mutation.rs`)

Every algorithm below that enumerates begins with `resolve` on the originals, before its first write; `None` is
the refusal of D-11 (ii).

- **`Range::to_string(&self, &EcsDom) -> DomString`** (unchanged signature): `resolve` (`None` → `""`); steps 2-5; step 2
  and the Text ends use `is_text_node`; step 4 is `contained_text_nodes`. Accumulate UTF-16 units and return `DomString::from_units`. Preserve isolated surrogates at either cut. Remove the old `extend_text_units` call here.
- **`LiveRangeRef::delete_contents(&self, &mut EcsDom) -> Vec<MutationRecord>`**: step 1 / 2 `read`; `resolve`
  (`None` → return no records; the registered range is not written); step 3 the
  same-CharacterData splice (the bridge's *replace data* steps collapse the range; no write); step 4
  `contained_roots`; steps 5-7 `boundary_after_removal`; step 8 `set_start_and_end`; step 9; step 10 one
  `apply_remove_child` per root; step 11.
- **`LiveRangeRef::extract_contents(&self, &mut EcsDom) -> Result<(Entity, Vec<MutationRecord>), DomApiError>`**
  (interim, RC-2b replaces the body and keeps the refusal): `read`, then `resolve` **before** the fragment is created
  (`None` → `Err` of kind `InvalidStateError`, elidex-defined, D-11; no fragment, no clone, no record); for same-Text step 4 clone the selected substring,
  append the clone to the fragment, then replace the original data. Return immediately without
  step 15. For the cross-container case use the three-part shape with (i) the moved set = `contained_roots` (D4's extract half), (ii) step 15's
  `set_start_and_end(boundary_after_removal)` written before the first mutation (D5's extract half), (iii) the
  same-container Element branch = the partition's `contained`. The `NodeKind::Text` guards, the flat fragment (D6) and
  the creation calls (P6) are unchanged. A same-container Comment range therefore still moves nothing and collapses to
  its start, as today (D7).
- **`LiveRangeRef::insert_node(&self, &mut EcsDom, node) -> Result<Vec<MutationRecord>, DomApiError>`**: `read` the
  start; step 1 (Comment or ProcessingInstruction start; `is_text_node` start with a null parent; start is `node`) →
  HierarchyRequestError; steps 2-5 (referenceNode from `child_list_uncapped(start).get(offset).copied()`, or the Text itself);
  step 6 `ensure_pre_insertion_validity(parent, node, reference, dom)?`; the ShadowRoot refusal (kept: the session's
  `apply_*` refuses a shadow root, and the refusal must precede the split, `mutation.rs:497–505`); step 7; step 8;
  if the reference equals node, advance it to node’s next sibling before removal.
  Step 9 calls `apply_remove_child` on the current parent if any, even for a same-parent move.
  Steps 10–11 read the reference index or parent length from the now current uncapped list,
  then add the insertion width (fragment child count before insertion or one).
  Step 12 calls `apply_insert_before` or `apply_append_child` on the detached input.
  Step 13 reads the live boundaries again and calls `set_end` only if now collapsed.
  Keep the session's ordinary move path unchanged. Step 6 replaces the local cycle checks.
- **`SelectionState::delete_from_document`** (`selection.rs:642`): after its gate, `registry.range_ref(id)` and
  `delete_contents` (a refusal is that call's empty result: nothing happens); remove the snapshot and write-back at 655–667. Preserve selection direction (§8).

### §4.4 The VM (`vm/host/range_proto_mutation.rs`, `dom_bridge.rs`)

Each of the three natives becomes: `require_range_receiver`; argument conversion; the `host_if_bound` gate;
`ctx.host().live_range_registry.range_ref(id)` (`None` → `detached_range_error`, InvalidStateError before entering the engine); the engine call with
`ctx.host().dom()`; `ctx.vm.commit_notify_records(records)`; for insertNode and extractContents, `dom_api_error_to_vm_error` on `Err`
(no record exists on either `Err`).
`commit_range_after_mutation`, the three snapshots, the transient `Range::new` carrier and the step-13 write are
deleted. `dom_api_error_to_vm_error` becomes `pub(super)`. `dom_selection_mutation.rs`'s `delete_selection_contents`
keeps its three-way split and its call. The exception's message becomes the engine's (VM-defined wording either way;
the name is what the tests pin).

### §4.5 The error contract — RC-1b's

Rev 2's §4.5 (the table of host decisions and their engine homes, and the two new `DomApiErrorKind` variants) is §4.1
of the RC-1b memo. What RC-1a uses of the contract is its mechanism only, for two errors whose kinds and mapper arms
exist at `1855906e`: insertNode's `HierarchyRequestError` and extract's refusal, `InvalidStateError` (§4.3, §4.4).
RC-1a adds no `DomApiErrorKind` variant and no mapper arm.

### §4.6 ECS-native check and layering

| Spec / OO notion | elidex form |
|---|---|
| a live range object the algorithm mutates in place | the existing registry map entry, reached by a handle; the bridge (an event consumer) moves it between the algorithm's own writes |
| "nodes contained in the range" as a filtered traversal | a partition of one node's tree children by index, plus recursion: a pure function of (`Bounds`, tree) |
| exceptions thrown by interface methods | a value (`DomApiError`) returned by the engine function and mapped once at the Script↔ECS boundary |

No component, no system, no event variant, no side-store, no HostData accessor. One type (`LiveRangeRef`) and three
plain structs (`Bounds`, `ChildPartition`, `Resolved`) are added. RC-1a deletes the host's transient
`Range` carrier. Range objects are not entities, so the side-store rule does not apply to the registry (umbrella
X2). `vm/host/` loses three algorithm fragments (the snapshot protocol, the collapsed test, the step-13 write) and
one exception decision (insertNode's HierarchyRequestError); it gains none (Layering mandate). The remaining Range /
StaticRange / Selection exception decisions leave `vm/host/` in RC-1b.

## §5. Populations

| Population (property) | Command at `872ca35c0` | Result | Complement |
|---|---|---|---|
| callers of the walk RC-1a deletes | `git grep -n -w 'next_in_preorder_global' -- crates` | 9: definition, import, 2 calls, 1 doc mention, 4 calls in tq's four unit cells (whose names also contain it; `-w` does not match those) | a private `fn`; no macro or re-export can name it |
| consumers of the contained set | `git grep -n -w 'contained_top_level_nodes' -- crates` | 8: definition, 2 calls (delete and extract), 4 doc mentions, 1 test comment | toString walks on its own (`:49`), listed above |
| production callers of the value mutators (D-6) | `git grep -n -E '\.(delete_contents\|extract_contents\|insert_node)\(' -- crates ':!*tests*'` | 4 (`selection.rs:658`, `range_proto_mutation.rs:78`, `:107`, `:149`) | test callers: 28 in three files (§0.4 D-6) |
| snapshot / carrier lines in the mutation natives | umbrella's second DoD grep (§0.2) | 13 | `range_proto.rs`'s `read_range` / `write_range` keep `split_dom_and_live_ranges`: they are readers and the boundary setters, not snapshot-then-commit |
| every write of a registered range's boundary from outside the bridge | `git grep -n -P '\.(start\|end)_(container\|offset)\s*=[^=]' -- crates/script/elidex-js/src/vm/host crates/dom/elidex-dom-api/src/selection.rs` | host: `range_proto_mutation.rs` 6 and `selection.rs` 4 (deleted). StaticRange now delegates validity to the engine, with zero such writes | the setters go through `Range`'s methods inside `write_range` / `with_range_mut`; those are the spec's own set steps, not algorithm write-backs |
| capped child reads in `range/` | `git grep -n 'children_iter(' -- crates/dom/elidex-dom-api/src/range ':!*tests*'` | 1 in the old preorder walk | zero after RC-1a |

## §6. Test and coverage plan

**First commit, shared validity check (PM 4090).** In `child_node/mod.rs` (416 lines at base),
replace all three bounded Document child scans at 107, 181 and 196 with the uncapped exposed
sequence. Preserve the reference and replacement exclusions. Test DOM §4.2.3 pre-insertion
validity on Document children preceded by 10,000 Comments. Reject a second Element after html,
a second doctype after a doctype, and a doctype after html with no reference child. Require
HierarchyRequestError, no tree change and no records. Include legal controls with only Comments.
Run against the shared check first and through Range step 6 after wiring the native. Keep this
commit separate from the remaining RC-1a changes.

**Additional observations required by PM 4090.**

- A4 and its mirror must include the terminal child prefix and suffix, respectively. On the same
  Text “ab”, [1,2) returns “b” with zero contained children. Test all three consumers.
- A12 on P=[a,x,b] selects x and reinserts x. The removal and addition each name P, x, previousSibling a
  and nextSibling b. Assert both complete records, in order, final [1,2), and unchanged ordinary move tests.
- A16 checks `common_ancestor` returns None directly. Also use a destroyed standalone Text at offset 1
  with live owner D and a separate live standalone Text at offset 1. The repaired copy starts at (D,0).
  Inspect the stored row and version without finalizing before and after each refused operation. Both
  must be identical. A direct handle test isolates this invariant from Selection's earlier gate.
- Use a test dispatcher that observes the registration before forwarding each event to the bridge.
  A5 and A5x must show the computed collapse point already at the first mutation (steps 8 and 15).
  For same-Text “ab” [0,1) the fragment append precedes the source replacement. At the append the
  source is still “ab” and the range still spans [0,1). Assert the fragment contains “a” and source ends
  as “b”. The source record alone cannot distinguish the order.
- Insert a parented Text t into itself at (t,1). Step 1 must throw HierarchyRequestError with no split,
  no records and no change to the parent or boundaries.


No WPT subset is claimed (umbrella §5). Engine-independent cells go to `range/tests_contents.rs` (NEW; `range/tests.rs`
is 678 lines and the new cells would take it past 1000), VM cells to `tests_range.rs` (572) and
`tests_range_stubs_validation.rs` (525), MutationObserver cells to `tests_mutation_observer/range_ops.rs` (740),
Selection cells to `tests_selection.rs` (902; if the two new cells take it to 1000 they go to
`tests_selection_preconditions.rs`, 807). Every engine cell registers its range in a registry whose bridge is
installed through `make_range_only_test_dispatcher`.

**Red-first cells.** "Today" is predicted by reading the code at `872ca35c0`, not run (no build was run for
this memo); the code PR runs each at its base first and records the result, and a green one falls under the umbrella's
green-branch rule. RC-1a's base is after the prerequisite (D-1), so a prediction that names the raw host index is
re-read there.

| Cell | Row | Shape and expectation | Today (predicted) |
|---|---|---|---|
| A1 | D1 | `<div><b>x</b><i>y</i>tail</div>`, range `(div, 1)`-`(tail, 2)`; toString = `"yta"` | red: `"xyta"` (the walk starts at the first child) |
| A2 | D2 | `<div>a</div><section><p>X</p><p>Y</p></section>`, range `(a, 0)`-`(section, 1)`; toString = `"aX"` | red: `"a"` (the walk breaks at `section`) |
| A2′ | D2 / the `to_string` facet | `<div>head<p>ab</p><span>X</span><u>Z</u></div>after`, range `(head, 1)`-`(div, 3)`; toString = `"eadabX"` | red: `"eadabXZafter"` (the end container is an ancestor: never met) |
| A3 | D3 | `<div>a<![CDATA[c]]>b</div>` (the CDATASection built by writing `NodeKind::CdataSection` on a Text entity in the test), range `(a, 0)`-`(b, 1)`; toString = `"acb"` | red: `"ab"`. If the entity cannot be built without a new production API, the coder stops and reports; no creator is added for the test |
| A4 | D4 delete | `<div><p>ab</p><span><b>X</b><i>Y</i></span></div>`, range `(ab, 1)`-`(span, 1)`; `b` removed, `i` kept; records: characterData on `ab`, then one childList removal on `span` | red: nothing removed |
| A4x | D4 extract | same range; the fragment's children are `"b"` (Text clone) and `<b>X</b>` | red: `<b>` not moved |
| A5 | D5 delete | `<div><p>ab</p><q>cd</q></div>`, range `(ab, 1)`-`(cd, 1)`; the range ends at `(div, 1)`-`(div, 1)` | red: `(ab, 1)` |
| A5x | D5 extract | same; same final range | red |
| A5s | D5 Selection | `setBaseAndExtent(ab, 1, cd, 1); deleteFromDocument()`; `getRangeAt(0)` is `(div, 1)` collapsed | red |
| A6 | L3 | a second live range inside a removed node ends at the removal point; a second range at `(div, 2)` follows the removals | pin (expected green) |
| A7 | B × L | deleteContents where step 9's splice empties the start Text: the removed set is the one computed from the originals | pin |
| A8 | C-1, B × H | host `h` with `attachShadow` **before** `h.append(a, b)`; (i) same container `(h, 1)`-`(h, 2)`: `b` removed, shadow root still linked — pin (green today: the slice); (ii) `pre` Text before `h` in their parent, range `(pre, 1)`-`(h, 1)`: `a` removed, `b` and the shadow root kept; toString = `pre`'s tail + `a`'s text | (i) green; (ii) red (nothing removed: D4) |
| A8 (iii) | I × H, the ruling's counterexample | host `h` whose stored children are [shadow root, `a`, `b`]; `r.setStart(h, 1); r.collapse(true); r.setEnd(a, 0)`. The setter leaves the range collapsed at `(a, 0)`; `toString()` is `""`; `deleteContents()` commits zero records and `h`'s children are still [`a`, `b`] with the shadow root linked. A regression cell for toString and for deleteContents (two assertions blocks, one setup) | pin: green at RC-1a's base (the prerequisite makes the setter collapse). Red at the base means the prerequisite has not landed: stop (§9 item 0). At `1855906e` the setter leaves `(h, 1)`-`(a, 0)` |
| A9 | H, the upward step | shadow root `sr` holding `<p>in</p>`, the host followed by light text `post`; range `(in, 0)`-`(sr, 1)`; toString = `"in"` | red: `"in"` + `post` and every later Text (the walk climbs out) |
| A10 | D10 | `setStart(comment, 0); insertNode(span)` throws HierarchyRequestError; the comment has no child; no record | red: no throw, `span` becomes a child of the comment |
| A11 | D11 | (i) `setStart(div, 0); insertNode(doctype)` (a detached doctype), (ii) `setStart(document, 0); insertNode(text)` and (iii) `setStart(textInDiv, 1); insertNode(doctype)` throw HierarchyRequestError; tree and range unchanged, and in (iii) the Text is not split | red: all three insert (in (iii) after splitting) |
| A12 | D12 | `r.selectNode(x); r.insertNode(x)`: the range is `(P, i)`-`(P, i + 1)` afterwards | red: `(P, i)`-`(P, i)` |
| A13 | D-10 | a CDATASection start (built as in A3): *insert* splits it and inserts after the head | red: takes the child-container path |
| A14 | D-11 (ii), inverted | boundaries written with the raw `set_start` / `set_end` on the registered range: (a) one Element `(div, 2)`-`(div, 1)`; (b) the host pair `(h, 1)`-`(a, 0)` itself; (c) `<div><p>ab</p><q>cd</q></div>`, `(cd, 1)`-`(ab, 1)`; (d) one Text `(ab, 2)`-`(ab, 1)`. For each: toString is `""`; `delete_contents` returns no records, the tree is node-for-node the same, the Text data are unchanged, the registered range is unchanged; `extract_contents` is `Err(InvalidStateError)` and the world's entity count is unchanged (no fragment, no clone); none panics | not predicted; run at the base and recorded (a panic at the base is a red) |
| A14s | D-11 (ii), Selection | (c) as the selection's range (written raw), `delete_from_document`: nothing changes | as A14 |
| A15 | D-11 (ii), no spine | shadow root `sr` of host `h` holding `<p>in</p>`, light text `post` after `h`; range `(in, 0)`-`(post, 1)` written raw. Same four expectations as A14; `in` is not spliced | as A14 |
| A16 | D-11 (ii), different trees | start in a detached subtree, end in the document, written raw. Same four expectations | as A14 |
| A17 | D-11 (i) | `P` with 10,003 Text children inside `G`; range `(c, 0)`-`(G, index(P) + 1)` with `c` the 10,002nd child, written raw. `contained_roots` is the 10,003rd child alone; toString is `c`'s data followed by the 10,003rd child's. Exercise enumeration and toString without relying on a mutation cutoff. | not predicted; recorded |
| A18 | §4.1, the clamp | `<div>` with 3 children, `(div, 1)`-`(div, 99)` written raw: not a refusal; the contained set is children 1 and 2 | pin (recorded) |

VM cell for D-11's script-visible result: an inverted registered range (reached through the engine handle in the
test harness, not through a setter) makes `extractContents()` throw a DOMException named `InvalidStateError`, and
leaves `toString()` `""` and `deleteContents()` a no-op.

**Pins (RC-1a, expected green today).** *insert* step 1's other arms (parentless Text start; start is `node`); the
ShadowRoot refusal before the split (`range_insert_node_rejects_shadow_root_before_split`, moved onto the handle); a
collapsed range stays extended over the inserted node; a fragment `node`; `LiveRangeRef`: `range_ref` of an
unregistered id is `None`, `read` applies the dangling collapse to its own entry, a write is seen by the registry's
`with_range`. L4 has no cell of its own: every engine cell runs with the bridge installed, and an algorithm that held
the mutex across a mutation would deadlock in every one of them.

**Retargeted cells (tq's; the population must not shrink).** `range/tests.rs:544-573`,
`next_in_preorder_global_does_not_enter_shadow_root_{a,b,c,d}`, call the deleted function. Each becomes a cell on
`contained_roots` / `contained_text_nodes` over the same four `LightShape`s: four cells before, four after, same
shapes. Exclude the shadow tree for light-tree ranges. Preserve the positive case c:
for sr=[span("in")] select (sr,0) to (sr,1), assert roots [span] and string “in”, then delete and
verify a second range at (in,1) moves to (sr,0). tq's other cells (`delete_contents_over_host_*`,
`extract_contents_over_host_*`, `to_string_over_host_*`, the VM `range_to_string_skips_shadow_tree_text_p3{a,b,c}` and
its Selection and MutationObserver cells) keep their expectations and move onto the handle.

**Additional regressions at the refreshed base.** Retarget all 12 calls in `tests_position.rs` to registered
handles. Preserve the wide and shadow cases. In W8 the ordered stale offsets clamp to the end. In W8b
the reversed offsets must now return the D-11 refusal from extract with zero new entities, replacing
the old empty-fragment assertion. Keep delete and string empty in both cases. Test a string cut between
surrogate halves. Exercise the #1487 version checks in §4.2.1 with a range associated with Selection.

**U and C4.** Exercise a missing registration directly and assert InvalidStateError before mutation.
Add a separate engine test with `#[ignore = "VM P4 C4: preserve a held Range across same-document brackets"]`.
Create a noncollapsed Range, hold the wrapper, unbind, bind the same document and assert its endpoints and
a successful setter. C4 removes the ignore at cutover (VM P4 L-6). Never pin detachment on rebind.

**E2 (queue order, equal under both models).** deleteContents over one connected custom element: one
`disconnectedCallback`, observed at the next checkpoint; insertNode moving one connected custom element with no
custom-element descendant: `disconnectedCallback` then `connectedCallback` of that element; the same through
`deleteFromDocument`. No cell interleaves two elements.

**The error-contract cells** (each folded throw's exception name, the newly fallible engine methods, the mapper
cell) are §6 of the RC-1b memo.

## §7. Mutants (run at the final head only; two at a time)

| Mutant | Site | Killed by |
|---|---|---|
| M1 | `partition_children`: `hi = index(last_partial) + 1` | A4, A8 (ii) |
| M2 | `partition_children`: `lo = index(first_partial)` | A5 (the start's ancestor is removed), A4x |
| M3 | `boundary_after_removal`: `index` in place of `index + 1` | A5, A5x, A5s |
| M4 | `contained_text_nodes`: descend through the stored first child | the four retargeted cells; tq's P3 cells |
| M5 | `insert_node`: step 13's collapsed test read before step 7 | A12 |
| M6 | `insert_node`: step 6 moved after step 7 | A11 (iii) (the Text must not be split) |
| M7 | `delete_contents`: step 8's write omitted | A5 |
| M8 | `to_string`: step 4 over `Text` only | A3 |
| M10 | `resolve`: the order test (case 3) removed | A14 (a)-(d) (a panic or a non-empty result) |
| M11 | `resolve`: the spine membership test (case 2) removed | A15 |
| M12 | `common_ancestor`: replace None with the public method’s fallback (the end node's root) | A16 direct common ancestor assertion |
| M13 | `resolve`: on inversion, swap the two ends and continue | A14 (c) (nodes removed), A14 (d) (data spliced) |
| M14 | a start-spine level's upper end = `dom.children_iter(parent).count()` in place of `list.len()` | A17 |

Additional mutants: collapse after the first mutation (A5/A5x), splice before the clone append
(same-Text dispatch trace), combine removal and insertion (A12 sibling fields), skip step 1’s
start-is-node check (parented Text), repair the stored row during read (A16 version),
omit a terminal interval (A4 and mirror), suppress all shadow descent (case c), and reintroduce
each bounded validity scan (three wide Document cases). The Comment step 1 arm can give the
same exception as step 6, so exception name alone does not distinguish it.

## §8. Slots, edges, hand-offs

**Closed by RC-1a (closure texts for the PM; the memo edits no ledger).** `#11-range-tostring-boundary-text` (D1-D3);
`#11-range-contained-enumeration-end-element` (D4); `#11-range-delete-extract-new-boundary` (D5, all three callers);
`#11-range-insert-node-step13-timing` (D12); `#11-range-insert-node-validity` (D10, D11 and its CDATASection facet);
the `to_string` facet of `#11-range-full-impl` (the slot itself stays open for RC-2b / RC-3 / RC-4).
`#11-selection-error-fold` and facet (f) of `#11-selection-api-algorithm-conformance` are closed by **RC-1b**, not
here (its memo §8). PM 4088 assigns the wording corrections in `#11-range-comment-claims-vs-behaviour`
to a separate comments PR. Update the affected comments again when replacing their implementations.
The partial-ancestor fragment and cloneContents remain RC-2b work.

**Not closed.** `#11-range-compare-points-shadow-index` (D-1): closed by the tree-model program's `tidx` (PM 1384),
RC-1a's prerequisite. Rev 1's proposed annotation of its row ("the contained set no longer reads the boundary-point
index …") is withdrawn: the contained set still depends on that index through its input (D-1).

**Selection and bridge scope.** Preserve direction through deletion and propagate changes via
`edit on RegisteredRange`. The selection work already landed at this base. RC-1a changes neither
the lifetime of an association nor the removal snapshot in the bridge. Do not claim either bridge slot.

**Edges.**

- **`tidx` → RC-1a** (D-1; ruling r3 Q-1 = B; PM 1384). RC-1a's code PR is based on a main where
  `child_index_in_ancestor`, `child_index` and `node_length` count over the same uncapped exposed child list, which
  was delivered by #1388. D-1 and A8 (iii) verify it again at the code PR base.
- **RC-0a → RC-1a; RC-2a → RC-1a; RC-1a → RC-1b; {RC-2a, RC-1a} → RC-2b** (PM 1374; the program's own edges, in the
  umbrella's §1 and §9 as its erratum writes them). RC-0a landed (#587); RC-2a → RC-1a is the program order of PM
  249, with no code dependency.
- **Tree-model `tc`**. RC-1a adds child-side reads (`child_list_uncapped` in `containment.rs` and `insert_node`) that
  `tc`'s census must count. `tc` follows RC-1a and renames those reads with `tidx`'s.
- **Tree-model `ta` / `tr`**. `containment.rs` adds stored-parent climbs (`get_parent`, `is_ancestor_or_self`) that
  `ta` re-types and `tr` flips with the rest of `range/`. (The null-parent step's contact with `tr` is RC-1b's.)
- **PR #838** has landed; RC-1a's code PR re-measures every cited line at its base.
- **PM 1372** (D-9) was settled by #844.
- **RC-2b** consumes `resolve` / `Resolved` (its partition and ordered roots), `Bounds`, `boundary_after_removal` and
  `LiveRangeRef` unchanged, keeps extract's refusal (D-11), and keeps A4x / A5x / A14-A16 green on its rewritten
  body.
- **RC-1b** lands on RC-1a: it finds `dom_api_error_to_vm_error` visible to the Range natives and
  `range_proto_mutation.rs` already engine-decided, and edits functions of `selection.rs` and
  `dom_selection_mutation.rs` that RC-1a does not touch (§1).

**Hand-offs.** H-1 (PM): the closure texts above. H-2: RC-1b's (the `tr` row; done by the tree-model umbrella's
erratum of 2026-12-03, RC-1b memo §8). H-3 (PM): the umbrella's erratum corrects its §1 row and its order text;
the D13 items and DoD greps 3-4 of its §5.1 are left as written and are read through the erratum (superseded by PM
747 Q-2 / PM 1384, as §0.3 item 1 records). H-4 (implementer): DOM-Codex implements after ratify (PM 1356 / 1358);
every "predicted" cell of §6 is run at the PR's base before the fix, and the red runs go into the PR body.

**Items for plan-review** (the ruling sends the first two there; they are not part of its verdict).

1. *The index space past 10,000 siblings.* Whether `child_index` / `node_length` (capped at `1855906e`) and
   `child_list_uncapped` can disagree anywhere RC-1a reads a position. This memo's answer: inside the enumeration
   they cannot, because it calls neither (D-11 (i), §9 item 5a); at the enumeration's input they agree once the
   prerequisite has landed (D-1). Review the remaining descendant snapshot limit separately from
   the position of a sibling. Check the position used by insert steps 4 and 10–11 too.
2. *The claim that an RC-1a axis meets an RC-1b axis only at X × E.* Rev 2 added axis I here; its pairs are I × B,
   M, L, H, X, and I × X is again the X × E mechanism (extract's refusal through the one mapper). Plan-review
   verifies the claim against the pair tables of both memos (§2 here, §2 of the RC-1b memo).
3. *D-11's script-visible result* (`extractContents()` throwing an elidex-defined `InvalidStateError` on refused
   input, while `toString()` / `deleteContents()` return quietly). The ruling fixes "no nodes" and not this result;
   it is this memo's decision and is reviewed as one.

**Updated width audit.** The r3 counterexamples describe the old base. At `872ca35c0`,
`tree/navigation.rs::index_in_parent` (#863) and `tree/walkers.rs::sibling_order` (#1437)
both bound walks by the world's entity count. Neither truncates a well-formed chain at its former
fixed limit. #1388 also skips the shadow root for exposed positions. Separately,
`collect_inclusive_descendants` still calls `children_iter` at each level. The width risk concerns
a descendant missing from the removal snapshot, not the removal index. Keep A14–A18 independent
of the continued existence of any of those defects.

**Adopted decisions (PM 1374, 2026-12-02; PM 1384, 2026-12-03).** The ruling r3 is adopted in full (PM 1374), and
PM 1384 names the slice that delivers its Q-1 prerequisite. Both umbrellas carry them as errata of 2026-12-03 (the
Range umbrella: §1's rows and edges, §9's order; the tree-model umbrella: the `tr` row and §7.2). What they mean for
RC-1a:

- *Q-1 = B, with PM 1384.* RC-1a depends on the delivered tree-model slice `tidx` (D-1; *Edges*). D-11's three conditions are
  RC-1a's own and do not wait.
- *Q-2: RC-1 is RC-1a and RC-1b.* The edges (PM 1374): RC-0a → RC-1a; RC-2a → RC-1a; RC-1a → RC-1b; {RC-2a, RC-1a}
  → RC-2b; **{RC-2b, RC-1b} → RC-3**; **RC-4 waits on neither RC-1a nor RC-1b**. RC-3 waits on RC-1b because
  surroundContents uses extract and RC-1a's insert, whose contract includes RC-1b's `InvalidNodeTypeError` kind and
  its host mapping; the records-plus-error carrier of D-5 stays with RC-3, its first consumer.
- *RC-1a's completion is not E3's completion.* Between RC-1a and RC-1b the engine decides insertNode's and
  extractContents' errors while the host still decides every other Range, StaticRange and Selection exception: two
  forms exist side by side for that interval. It ends at RC-1b, whose owner (L3), scope and removal list were fixed
  when the split was approved (PM 1374; RC-1b memo §1) and which closes `#11-selection-error-fold` and facet (f).
  RC-1a's PR body and closure texts do not claim E3.
- *Q-3 = A.* RC-1b moves the null-parent step into the engine (D-8 of its memo). Nothing in RC-1a depends on it or
  on its order against `tr`.
- Named by the ruling and owned elsewhere: `setStartAfter(shadow root)` accepting the stored parent (the host) is
  `tr`'s and RC-1b's.

## §9. 1000-line audit and definition of done

**1000-line audit** at `872ca35c0`. Production files: range mutation 615, mod 503, live 574, selection 791,
range_proto_mutation 239, dom_bridge 755, dom_selection_mutation 324. Test files: range tests 678,
tests_position 413, selection_tests 890, VM tests_range 572, tests_range_stubs_validation 525,
tests_mutation_observer/range_ops 740, tests_selection 902, tests_selection_preconditions 807.
Use the new containment and contents test modules in §4 and §6. Split before exceeding 1000 lines.

**Ruling r3 Q-1 acceptance checks.** (i) Inspect all partition and spine bounds against the
same uncapped list at each level, including A17. (ii) For A14, A15 and A16 refuse the entire operation
before writing a boundary or a character, creating a node or emitting a record. No swapping or
continuing into a partial subtree. (iii) Run each case and its M10–M14 control, A8 (iii) on both
base and head, and the C4 and version checks of §6. Record the intentionally ignored C4 test separately.

**Removal checks.** Search production and tests under `crates` for `children_between_offsets`.
The base has five hits (definition, import and three calls). The implementation head must have no hits. Check that
the three shared Document validity scans no longer use the bounded iterator. Run the additional
§6 observations and §7 mutants and record each result.

**Definition of done.** Greps use `-w` or `-P` where a word boundary matters (`git grep -E` drops `\b` silently);
every grep that must return nothing has a positive control that returns a known hit with the same expression.

0. *Base (D-1).* The PR's base contains the prerequisite: the bodies of `child_index_in_ancestor`, `child_index`
   and `node_length` are read at the base and each counts over the uncapped exposed child list, and A8 (iii) is
   green at the base. If either fails, the code PR stops; RC-1a does not carry a D13 (a) fix or a stand-in for it.
1. Each of A1-A5s, A8 (ii), A9-A13 was red at the PR's base and is green at its head, or is recorded under the
   green-branch rule; A6, A7, A8 (i), A8 (iii), A18 and the pins are green; A14-A17 (D-11 (iii)) were run at the
   base, their results recorded, and are green at the head; the red runs are in the PR body.
2. `git grep -n -E 'contained_top_level_nodes|next_in_preorder_global|commit_range_after_mutation' -- crates` →
   nothing (no `-w`: the retargeted cells' names change too). Control: the same command at `872ca35c0` → 24 lines.
3. `git grep -n -E 'with_range_mut|with_range\(|Range::new|split_dom_and_live_ranges' --
   crates/script/elidex-js/src/vm/host/range_proto_mutation.rs` → nothing. Control: at `872ca35c0` → 13; and at the
   head the same expression on `crates/script/elidex-js/src/vm/host/range_proto.rs` still hits (`read_range`).
4. `git grep -n -E '\.(delete_contents|extract_contents|insert_node)\(' -- crates ':!*tests*'` → exactly the four
   handle calls (three natives, `delete_from_document`); `git grep -n -P 'fn (delete_contents|extract_contents|insert_node)\('
   -- crates/dom/elidex-dom-api/src/range` → three definitions, each in an `impl LiveRangeRef` block.
5. `git grep -n 'children_iter(' -- crates/dom/elidex-dom-api/src/range ':!*tests*'` → no line in `containment.rs`
   or `mutation.rs`. Remove the one remaining preorder iterator in mod.rs.
   `git grep -n -w compare_points -- crates/dom/elidex-dom-api/src/range/containment.rs crates/dom/elidex-dom-api/src/range/mutation.rs` → nothing.
   Control at `872ca35c0`: six matches in mutation.rs.
5a. *One index space (D-11 (i)).* `git grep -n -w -E 'node_length|child_index|child_index_in_ancestor|children_iter'
   -- crates/dom/elidex-dom-api/src/range/containment.rs crates/dom/elidex-dom-api/src/range/mutation.rs` → nothing.
   Control: the same expression on `crates/dom/elidex-dom-api/src/range/boundary.rs` hits at the head, and on
   `range/mutation.rs` at `872ca35c0` hits the import and length read.
5b. *Refusal before the first write (D-11 (ii)).* `git grep -n -F 'Resolved {' -- crates/dom/elidex-dom-api/src/range
   ':!*tests*'` → two lines, the struct and the one construction inside `resolve`; every `pub(crate) fn` of
   `containment.rs` that returns nodes or a boundary takes `&Resolved` (read, and listed in the PR body); in each of
   `to_string`, `delete_contents`, `extract_contents` the `resolve` call precedes the first `apply_*`, the first
   `create_*` and the first `set_start_and_end` (read, and stated per function in the PR body). M10-M14 are killed.
6. `git grep -n 'dom_exc_' -- crates/script/elidex-js/src/vm/host/range_proto_mutation.rs` → the three stub
   NotSupportedErrors only. Control at `872ca35c0` gives 4.
7. `git grep -n -P 'reg_range\.|\.end_container = range\.' -- crates/dom/elidex-dom-api/src/selection.rs` → nothing
   (the write-back). Control: at `872ca35c0` → 4 lines (`:663–666`).
8. tq's cells: the four retargeted cells exist under their shapes a-d; every other tq cell passes unchanged.
9. Hygiene (umbrella §6, RC-1 rows): the delete doc's "B1.2d-ii plan §11 carve" sentence is gone; the test helper
   `elem` (`selection_tests.rs:17-18`) is used by a cell or deleted with its `#[allow(dead_code)]`. Citation rule: the
   umbrella's four patterns and the step grep are run on the edited files at the head; every § and step on a line
   this PR writes was looked up with `webref`, and the counts and dispositions are in the PR body (base counts for the
   ten files after #838: 136 step-pattern lines, 41 synonym-pattern lines; no "§5.5" left outside
   `static_range_proto.rs`, where §5.5 is correct).
10. `cargo test -p elidex-dom-api --all-features`, `cargo test -p elidex-js --all-features`, then `mise run ci`.

Items 11-15 of Rev 2 (the error contract) are §9 items 1-5 of the RC-1b memo.

## Questions — status

All three are decided (ruling r3, adopted PM 1374); none is open.

- **Q-1 (RC-1's order against `tc`) — B**, with **PM 1384**: PM 747 Q-2 stands as amended. Rev 1 argued that the two
  orders differ only in accessor names; that was wrong, because it looked at what the enumeration calls and not at
  what it is given (D-1). RC-1a lands after the tree-model slice `tidx` (§8 *Edges*).
- **Q-2 (split into RC-1a and RC-1b) — PASS with two conditions, adopted.** Applied in Rev 3: this memo is RC-1a's,
  the RC-1b memo is RC-1b's, and the conditions are in the umbrella's erratum (§8 *Adopted decisions*).
- **Q-3 (the null-parent step) — A** (the engine, in RC-1b). Its decision record, both precedents and the two orders
  against `tr` are in the RC-1b memo (D-8) and the tree-model umbrella's erratum.
