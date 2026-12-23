# Nested formatting contexts: a measuring layout is answered from the one before it

Layout · umbrella plan, draft 2, 2026-12-23 · PM 2744 (one mechanism for flex, grid, tables and multicol; it
withdraws PM 2711's "no general mechanism"), PM 2752 (the architect's boundaries B1 to B7 bind this plan), PM 2755
(the two layout writers are removed first) · the boundaries are in the PM records,
handoff/architect/rulings/2026-12-23-kept-layout-result-boundaries.md ("the ruling") · receives slots
`#11-nested-flex-grid-items-laid-out-twice` and `#11-nested-table-cells-laid-out-twice` (both Re-eval-date
2026-12-31) · code read at main 978424cb5. Draft 2 sits on 184293d71 (#1166: a
size that mixes a length and a percentage reaches layout as a pair, `Dimension::Calc`). The function names, the 24
call lines of §4.1 and the greps of §4.2 were checked again there; the readings themselves were not repeated

The architect's structure review of draft 1 is PASS with five conditions (PM records,
handoff/architect/reviews/2026-12-layout-reuse-within-pass.md-198b30d2.md; adopted by PM 2763). Draft 2 applies them;
§9 says where. Next steps: `/elidex-plan-review`, then one plan per unit (§6). This memo decides
the direction, the mechanism, the units and their order. It does not design a unit's code.

"Read" marks a fact taken from the source at 978424cb5. "Measured" marks a number someone ran; its source is named.
"Derived" marks a number worked out from the code and not run. No cargo command was run for this memo.

Words: a **content layout** of a box is one run of its formatter (block, flex, grid, table or multicol) over its
children. A **probe** is a layout whose input has `is_probe` set: its caller uses the returned box and nothing it
wrote survives the pass. A **definitive** layout is one that is not a probe. A **measuring call** is the probe a
formatter makes to learn an item's size; the **placing call** is its later layout of the same item at its final
position. A **percentage** size means one that needs a reference to resolve: a percentage, or a `calc()` that mixes a
length and a percentage. The **entry** is `dispatch_layout_child`, the function every formatter calls to lay out a child.

## §1. Purpose and answer

**The defect (measured, handoff/layout/nest-measure-978424cb.md in the PM records).** With all sizes auto, the
innermost box of d nested flex containers has 3^d content layouts (81 at depth 4, 6,561 at depth 8, about 1 s per
layout), and of d nested grids or tables 4^d (256 and 65,536, about 11 s). The intrinsic plan
(docs/plans/2026-12-intrinsic-contribution-producer.md) removes the layouts that measure widths. That leaves 2 per
level, so 2^d (derived).

**Why "the same inputs" is not the rule.** PM 2744 asks that "a second layout with the same inputs uses the result
of the first". In the code the two remaining calls never have the same inputs (§4): the placing call carries the
item's final block size, a real position, used margins and the parent's `is_probe`, and the measuring call carries
none of them. A key that compares inputs field by field hits nothing, and the count stays at 2^d (§4.3). The repeat
that nesting multiplies is a different one: when a container is laid out a second time, it **measures its items
again**. Those measuring calls differ from the earlier ones only in inputs the item's layout did not read (most
often whether the containing block has a definite block size, which only a percentage block size reads).

**The answer.**

1. A layout records which of its inputs it read, and returns the record (§5.2).
2. The result of a probe is kept on the entity, with that record. A later probe of the same entity whose input
   agrees with the kept one **on every input that was read** is answered from it, without a content layout (§5.3).
3. This is decided in one place, the entry. No formatter keeps anything of its own (§5.3).
4. A definitive layout always runs. Nothing is moved and no subtree is rewritten, so the state after a pass is the
   state without the mechanism (§5.4).
5. A result that read an input which cannot be compared (the position of a scrollport edge, the parent's floats, a
   fragmentainer, a break token, subgrid tracks) is not kept (§5.6).
6. Kept results live for one layout pass. Inside a pass they stay valid because layout writes no render input;
   §5.8 says what enforces that. Crossing passes is described only (§5.9).

**The target.** Every box has a constant number of content layouts per pass, whatever its depth: 3 after the
mechanism's flex unit and PR 5, and 2 with the rule of §5.7 (derived, §6.2). `#[cfg(test)]` counting tests assert
the maximum over all boxes of a tree, for flex rows, flex columns, grid, tables, mixes and nested multicol (§7).

**Order in one line (§6).** PR 5 of the intrinsic plan goes first and takes flex from 3^d to 2^d; the stack unit
and the writer-removal PR land beside it; then the tracked input (unit K0) and the kept result (unit K1) take flex
to a constant. Grid follows PR 4, tables follow BX-2b, and nested multicol becomes a user with no memo of its own.

Not in scope: reuse across passes (§5.9); `LayoutBox` positions relative to the parent (PM 2763); keeping
min-content and max-content contributions (PM 2762, §10.1); a cap on depth or on the number of passes of a search,
which would change results (PM 2711, kept by the ruling).

## §2. Coupled invariants

The work is edge-dense: the read record crosses every formatter, fragmentation, the probe flag and the state render
reads. Six invariants hold at once.

- **R — Reads are complete.** A layout's result is a function of the inputs its record names and of the render
  inputs of its subtree (style, tree, text, fonts, natural sizes). A read that the record misses would give a
  wrong hit, so the inputs that are read only sometimes are reachable only through accessors that record (§5.2).
  A result whose record names an input that cannot be compared is not kept (§5.6).
- **I — Render inputs do not change inside a pass.** Layout writes no `ComputedStyle` and no tree (§5.8). This is
  what lets a pass-long value need no version (§5.5).
- **D — A definitive layout always runs.** Only probes are kept and only probes are answered. Every component
  render reads is written by a definitive layout, as on main (§5.4).
- **P — Sizes do not depend on position.** A kept size computed at one offset is returned for a request at
  another. It holds after the stack unit; the readers of an absolute position that remain are named in §5.4.
- **L — Lifetime is one pass.** A kept result exists only while a pass guard is alive, and no entity holds one
  after the guard is dropped, on return or on unwind (§5.5).
- **C — Cost.** Each box has at most a constant number of content layouts per pass, and a hit costs O(1) (§6.2).

| Pair | Required intersection |
|---|---|
| R × I | The record names layout inputs only. What a layout reads from the World (styles, children, text) is not recorded, and is constant by I. A layout that writes a render input makes R false without any record showing it, so I is enforced by structure and not by a check at the entry (§5.8). |
| R × D | A hit returns the kept box and publishes only the entity's own `LayoutBox`. That is sound because a probe's caller reads nothing else of what the probe wrote (§5.4, obligation K1-a). The record has to be complete for sizes only; no kept value feeds a component render reads. |
| R × P | The offset is not a recorded input, so a read of an absolute position must be a recorded read of its own: the scrollport edge position (§5.6). The other position readers are removed by the stack unit or named (§5.4). |
| R × L | Fonts, the viewport and natural sizes are not in the record. They cannot change inside a pass, and the guard removes every kept result before they can (§5.9, piece 2). |
| R × C | A read recorded where the value was not needed costs hits, never correctness. The count tests fail when a formatter reads an input eagerly (§7), so over-recording is caught by C's tests and under-recording by D's. |
| I × D | The removed writers (§5.8) write nothing in production today, so removing them changes no result. The PR shows that by a check that runs under the whole test suite before the deletion. |
| I × P | None: positions are layout outputs, not render inputs. |
| I × L | Between passes anything may change. The guard ends the lifetime at the pass's end, so I is needed only for the duration of one pass (§5.5). |
| I × C | A subtree whose layout still writes (a table, until BX-2b) reports that as an unkeepable read, which reaches every box around it through the record. Such chains keep today's cost until BX-2b (§5.6, §6). |
| D × P | A definitive layout computes its positions itself. No kept value holds an absolute coordinate (B3): the kept box is stored relative to the request's offset. |
| D × L | Dropping the guard removes only the kept component, never a `LayoutBox`, an `InlineFlow` or a fragment. |
| D × C | Because a definitive layout always runs, a box that a formatter places twice definitively (a block laid out again at the top of the next column) is laid out twice. That shape stays exponential and is named (§8.3). |
| P × L | None. |
| P × C | If the offset were an input, every measuring call (at the zero point) and every repeat at a new position would miss. P is what lets the offset stay out. |
| L × C | The guard removes the kept components with one query at the end of the pass, O(number of entities that hold one). A probe outside a pass keeps nothing, so tests that call a formatter directly behave as on main. |

## §3. Spec coverage map

The skeleton is from `.claude/tools/webref coverage-map`; quoted prose is from `.claude/tools/webref body`. No
specification says how often an engine lays a box out. The rows are the steps whose two layouts this plan keeps
apart, and they are the reason the placing layout cannot be dropped.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS FLEXBOX 1 §9.4 Cross Size Determination | "Determine the hypothetical cross size of each item by performing layout … with the used main size" | the measuring call; skipped where the item has a definite cross size (engine-defined shortcut, read) | `layout_items_cross` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | "Determine the used cross size of each flex item … If the flex item's cross size changed as a result, redo layout for its contents, treating this used size as its definite cross size so that percentage-sized children can be resolved" | the placing call: its block size is definite, so it is a different question from the measuring call | `relayout_item_at_position` | ✓ | yes |
| CSS FLEXBOX 1 §4.5 Automatic Minimum Size of Flex Items | content size suggestion | the 1px probe; runs only where the minimum is `auto` (§4.1) | `compute_automatic_minimum` | ✗ (PR 5 of the intrinsic plan) | yes |
| CSS GRID 2 §12.1 Grid Sizing Algorithm | step 2: "To find the inline-axis available space for any items whose block-axis size contributions require it, use the grid column sizes calculated in the previous step" | the measuring call for rows | `row_contributions` | ✓ | yes |
| CSS GRID 2 §12.5 Resolve Intrinsic Track Sizes | column contributions | the two width probes | `measure_item_content` | ✗ (PR 4) | yes |
| CSS TABLES 3 §3.8.2 Computing Cell Measures | min-content and max-content width of a cell | the two width probes | `compute_column_widths` | ✗ (PR 2) | yes |
| CSS TABLES 3 §3.10.2 Row layout (first pass) | "cell heights are considered auto, their width … is forced to the widths … of the columns they span" | the measuring call | `layout_table`, first cell loop | ✓ | yes |
| CSS TABLES 3 §3.10.3 Row layout (second pass) | "a second layout pass of the table-cell content will happen once height distribution has concluded" (quoted from §3.10.2) | the placing call, with a definite percentage basis | `layout_table`, second cell loop | ✓ | yes |
| CSS MULTICOL 1 §7 Filling Columns | balanced columns; the method is unspecified | probe, trial passes and last pass of the search | `fill_columns_balanced` | ✓ | yes |
| CSS SIZING 3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes | a percentage against an indefinite size | the one input the measuring and the repeated measuring call differ in for ordinary content (§4.2) | `AxisSizing` | ✗ | yes |
| CSS BREAK 3 §5.1 Breaking into Varying-size Fragmentainers | fragmentainer size may differ per fragment | why a layout that read a fragmentainer or a break token is not kept (§5.6) | the entry | ✓ | no |

**Breadth**: K=6 specs, M=11 entries (verified 2026-12-23 by `.claude/tools/webref coverage-map`, which reports
"split default" at K≥6). **Split decision**: split. This memo is the umbrella; §6 cuts the work into units, each
with its own plan and `/elidex-plan-review`.

### §3.1 User-input touch audit

- Page CSS controls nesting depth, `display`, sizes and percentages, so it controls both the cost and what a
  layout reads. The change lowers the cost of nesting from exponential to linear in the number of boxes, for trees
  outside the shapes of §8.3.
- A page can still build the shapes of §8.3. Each has a named receiver.
- Adjacent code: `MAX_LAYOUT_DEPTH` (1000) is unchanged. The kept component holds at most `MAX_KEPT` (NEW) kept results
  per entity (§5.3), so page content cannot grow it without bound.
- No new input reaches the engine.

## §4. The repeat sites

### §4.1 Every site that lays a box out more than once (read at 978424cb5)

Child layout is called on 24 lines of production code in crates/layout, 13 of them as `(env.layout_child)(` and 11
through a `layout_child` parameter (verified 2026-12-23 via
`git grep -n 'layout_child(dom\|layout_child)(dom' -- 'crates/layout/**/*.rs' ':!**/tests/**' ':!**/tests.rs'`,
24 lines, and `git grep -c '(env.layout_child)('` with the same paths: atomic.rs 1, intrinsic/mod.rs 1,
positioned/layout.rs 2, flex algo.rs 2, flex helpers.rs 2, grid helpers.rs 1, grid position.rs 3, table helpers.rs
1). In production every one of them is `dispatch_layout_child`
(crates/layout/elidex-layout/src/layout/mod.rs); `layout_block_only` is for tests of one crate.

| Id | Site | What it asks | Runs when |
|---|---|---|---|
| F1 | flex, `collect_flex_items` (crates/layout/elidex-layout-flex/src/helpers.rs) | the item's main size, by a probe at the container's width (or 1e6 for `flex-basis: content`) | the flex basis does not resolve: `flex-basis: auto` with an auto main size, or `content` |
| F2 | flex, `compute_automatic_minimum` (same file) | the item's min-content main size, by a probe at 1px | the item's minimum main size is `auto` and its overflow is `visible` |
| F3 | flex, `layout_items_cross` (crates/layout/elidex-layout-flex/src/algo.rs) | the item's cross size at its used main size (the measuring call) | the item has no definite cross size |
| F4 | flex, `relayout_item_at_position` (same file) | the placing call | always |
| G1, G2 | grid, `measure_item_content` (crates/layout/elidex-layout-grid/src/helpers.rs) | the item's size at 1px and at the container's inline size | always |
| G3 | grid, `row_contributions` (same file) | the item's block size in its column span (the measuring call) | always |
| G4 | grid, `measure_in_area` (crates/layout/elidex-layout-grid/src/position.rs) | the item in its area, before alignment | for an item `start_input` rejects (below) or one aligned on a baseline; and then only if the box kept from G3 does not pass a hand-written test |
| G5 | grid, `position_items` (same file) | the placing call: directly from `start_input`, or after G4 | always, one of the two |
| T1, T2 | table, `compute_column_widths` (crates/layout/elidex-layout-table/src/helpers.rs) | the cell's width at 1px and at `f32::MAX / 4` | `table-layout: auto` |
| T3 | table, `layout_table`, first cell loop (crates/layout/elidex-layout-table/src/lib.rs) | the cell's height at its column width (the measuring call) | always |
| T4 | table, `layout_table`, second cell loop (same file) | the placing call | always |
| M1 | multicol, `probe_total_height` (crates/layout/elidex-layout-multicol/src/fill.rs) | the content's unconstrained height | a balanced fill |
| M2 | multicol, trial passes of `fill_columns_balanced` (same file) | whether the content fits a trial height; up to 10 | a balanced fill |
| M3 | multicol, last pass (same file) | the placing pass | always |
| A1 | absolutely positioned box, `layout_absolutely_positioned` (crates/layout/elidex-layout-block/src/positioned/layout.rs) | the content's block size | the block size is auto |
| A2 | the same function, its second call | the placing call | always |
| S1 | scroll container, `dispatch_layout_child` | the padding box, to set the scrollport edges before the content is placed (`scroll_limits.measuring`) | the box is a scroll container and the pass above it is not already measuring |
| O1 | orthogonal box, the measure in crates/layout/elidex-layout-block/src/intrinsic/mod.rs | the box's extent on its parent's inline axis, by a probe layout | an orthogonal child, where the "no probe" mark is off |

Laid out once per layout of their parent, so not repeat sites by themselves: a block child
(`stack_block_children`), a float, an atomic inline, a multicol spanner, a table caption (two call sites, read as
one for a top and one for a bottom caption; not read to the end).

**Why the measurement shows 3 for flex, not 4.** F1, F3 and F4 ran. F2 did not: it runs only for a minimum of
`auto`, and in elidex the initial value of `min-width` and `min-height` is 0 (`Dimension::ZERO` in
`ComputedStyle`'s default; the initial-value test in crates/css/elidex-style/src/inherit.rs expects
`Length(0.0)`). CSS Sizing 3 gives `min-width` the initial value `auto` (`webref body css-sizing-3
propdef-min-width`), so this is a defect against the specification, outside this plan (PM 2762, below). A page that
states `min-width: auto` gets 4 per level today (derived). The receiver is `#11-min-size-initial-value-auto` (Owner L1),
fixed after PR 5 of the intrinsic plan: before it, F2 would run for every item and nested flex would cost 4^d (PM 2762). For grid the 4 are G1, G2, G3 and G5 through
`start_input` (auto sizes, normal alignment); for tables T1 to T4 (derived from the code, equal to the measured 4).

### §4.2 What differs between two calls, and whether the item's layout reads it

This table is the evidence for B1. "Pair" names the two calls compared. "Reads it" says whether the layout of the
item, or of anything below it, reads the differing input, and when.

| Pair | Differing input | Reads it | So |
|---|---|---|---|
| F3 then F4, in one layout of the container | block size assigned: none, then the stretched or stated cross size, marked definite for percentages | always: it is the size of the item's box, and its children's percentages resolve against it | never the same question. F4 runs |
| | used margins: resolved from the style, then given with auto margins resolved | always, for the box | |
| | offset: the zero point, then the real position | after the stack unit, by no size (§5.4) | |
| | `is_probe`: set, then the container's own | it decides what is written | a probe result cannot stand in for a definitive layout (§5.4) |
| | containing block size on the cross axis: the container's, then the item's own when it stretches | only by a percentage block size or an orthogonal flow | |
| G3 then G5 | the area's block size: none, then the row span; with stretch it becomes the item's assigned block size | always, as for F4 | G5 runs |
| | offset, `is_probe`, `viewport` (dropped in G5), `layout_generation` | as above | |
| T3 then T4 | percentage basis on the block axis: the table's stated height, then the cell's row height | only by a percentage block size on the cell | T4 is definitive and runs |
| | containing block size: none, then definite; offset; `is_probe` | as above | |
| | `cell_box::assignment`: the same call in both | — | — |
| **F3 then F3, in two layouts of the container** (the container was measured, then placed) | percentage basis and containing block size on the block axis: none while the container's block size was auto, then its assigned size | only where the item has a percentage `height`, `min-height` or `max-height` (through `AxisSizing`), or is orthogonal (`available_height`), or forwards the value | **for ordinary content nothing read differs: the second F3 is answered from the first** |
| | the item's assigned main size | always; it is equal, because the container's main size did not change | |
| F4 as a probe, in two probes of the container | the assigned cross size: the line's cross size | always; equal when the line has the same cross size | answered when equal; a new content layout when the container was stretched (§5.7) |
| G3 then G3, T3 then T3, across two layouts of the container | as F3 then F3 | as F3 then F3. Until PR 4, grid also copies `input.containing.height` into G1 and G2 (`probe_area`), which counts as a read (§5.2) | answered; for grid only after PR 4 |
| F1, F2, G1, G2, T1, T2 across two layouts of the container | the container's inline size, where the container itself was laid out at two widths | always | a distinct question per width. PR 5, PR 4 and PR 2 remove these calls |
| M1 and M2, for a multicol nested in a column | fragmentainer: none in M1, the trial height in M2; the percentage basis on the block axis is the trial height | `layout_multicol` reads neither `fragmentainer` nor `break_token` (read: `git grep -n 'fragmentainer\|break_token' -- crates/layout/elidex-layout-multicol/src/lib.rs` finds only the spanner's `None`s; control: the same on fill.rs gives hits). The basis is read only by a percentage `height` or `max-height` | the nested container is answered in every pass after the first; with a percentage it is a new question per trial |
| M2 then M2, for a block child of a column | the fragmentainer | always: block layout breaks against it | not kept (§5.6) |
| S1 then the layout it precedes | `scroll_limits.measuring`; the scrollport edges | the entry reads `measuring` for a scroll container; the edges' positions are read by grid alignment of an overflowing item and by positioned layout | two questions; the second is definitive |
| A1 then A2 | assigned sizes, offset | always | A2 runs |

### §4.3 An equality key stays at 2^d

Take d nested flex rows with one item each, after PR 5, so that each level has F3 and F4. Let a level's container
be C and its item, the next container, be N.

- C is laid out twice by its own parent: once by F3 with no assigned block size, once by F4 with one.
- In C's first layout, N's F3 input has `containing.height` and the block part of `basis` empty, because
  `ctx.resolved_height` is `None` (read, `layout_flex` and `item_basis` of `FlexContext`). In C's second layout both
  hold C's assigned height.
- N's F4 input differs from its F3 input in the assigned block size (§4.2).

So N receives four inputs that are pairwise unequal as `LayoutInput` values, and an equality key runs four content
layouts of N for two of C: the factor of 2 per level remains, and the innermost box has 2^d. With the record of
§5.2, N's layout did not read the block basis or the containing block size, so C's second layout finds N's F3
kept, and N's probe F4 kept when the cross size is the same. N then has one content layout per distinct question:
the measuring call, the placing call as a probe, the placing call as the definitive layout. That is 3 at every
depth (derived; §6.2). The count test of §7 (case C1) is the one an equality key fails.

## §5. Design

### §5.1 The alternatives, and the choice

| Alternative | Removes | Cannot remove | Verdict |
|---|---|---|---|
| (a) Keep a result under a key of equal inputs | nothing in nested flex, grid or tables (§4.3) | the 2 per level | Rejected (B1) |
| (b) No kept value: the formatter lays the item out once and moves the laid-out subtree to its place (`shift_descendants`, the shifter relative positioning uses) | the pair F3/F4 where the placing call asks the same question | the pair where it does not, which is the default: a stretched item has a definite block size and the measuring call has none. To know that the difference was not read it needs the same read record. Every move walks the subtree, so a box is moved once per ancestor: n·d writes for n boxes nested d deep. The moved positions differ from freshly computed ones by f32 rounding, so state would no longer equal the state without the mechanism. It is per formatter, four times. It does nothing for multicol's trial passes | Rejected (B3, B4, B5) |
| (c) No kept value: a probe does not place its items (§5.7) | every placing call under a probe | a box is still measured once per layout of each ancestor: the count per box is its depth, not a constant. Nested multicol is untouched | Not enough alone; adopted beside the mechanism as §5.7 |
| (d) Keep the result of a probe with the record of the inputs it read; answer a later probe that agrees on them; always run the definitive layout | every repeated measuring call whose read inputs agree, in every formatter and in multicol's search, at one place | the definitive layout (one per box), and repeats whose read inputs really differ (§8.3) | **Chosen** |
| (e) Positions relative to the parent, so that a placed subtree never needs rewriting and (b) costs O(1) | with a read record, also the placing call | — | Out of this umbrella: it changes what render, hit testing and CSSOM read (the ruling, B3). PM 2763 |

What decides it:

- **Ideal over pragmatic** rejects (a): it is the short form, and it does not work.
- **One issue, one way** picks (d) over (b): one rule at one entry for four formatters and the search, against a
  rule per formatter. The same principle removes grid's own kept box (§5.3).
- **ECS-native first** and the Side-store→component rule put the kept value on the entity (§5.3).
- **設計優先** ("dead code is connected or deleted") gives §5.7: a layout whose output is thrown away should not
  place.

**The strongest argument against (d).** It does not make one layout do the work of two: every box still has a
measuring layout and a placing layout, where (b) with (e) would have one. And its soundness rests on the read
record being complete; a read the record misses returns a wrong size without any sign. The answer to the first is
the bound (a constant per box, against 3^d) and that (e) can be added later without changing the record. The
answer to the second is that the inputs in question cannot be read except through an accessor that records
(§5.2), and that a definitive layout never takes a kept value, so a wrong hit can only give a wrong size, which
the state comparison of §7 catches.

### §5.2 The read record (B1)

`InputReads` (NEW) is a set of flags, one per input a layout reads only sometimes. A layout's record is returned
to its caller in `LayoutOutcome` as a new field, `reads` (NEW).

| Flag | Input | Read when (at 978424cb5) |
|---|---|---|
| block basis | the block-axis part of `basis` | a percentage block size, minimum or maximum resolves (`AxisSizing`) |
| available block size | `containing.height` / `available_height_if_indefinite` | an orthogonal flow or a vertical writing mode sizes against it (`available_height`); relative offsets in percent |
| assigned block size | the block-axis part of `assigned`, with its definite mark | the box takes its block size from it, or hands it to its children |
| viewport | `viewport` | a fixed containing block |
| scroll measuring | `scroll_limits.measuring` | the entry, for a scroll container |
| scroll edge side | whether an edge is the low or the high side | grid's `start_input` |
| **scroll edge position** | the absolute position of an edge | grid alignment of an item that overflows its area (`place_axis`); positioned layout |
| **parent floats** | `float_ctx` | a box that does not establish a block formatting context |
| **fragmentainer**, **break token** | `fragmentainer`, `break_token` | block, flex, grid and table fragmentation; multicol's fill |
| **subgrid** | `subgrid` | a subgridded grid item |
| **wrote a render input** | — | set by a layout that writes a style or the tree: table layout, until BX-2b (§5.8) |

The flags in bold are the **unkeepable** ones (§5.6). Always compared, with no flag: the inline-axis parts of
`containing`, `basis` and `assigned`, the fit target, the item context, the used margins, the depth,
`layout_generation` and the writing mode of the basis. Not an input for this purpose: `offset` (invariant P),
`font_db` (one per pass), `is_probe` (only probes are kept and only probes ask).

Three rules make the record complete without a list kept by hand:

1. **A flagged input is reachable only through an accessor that sets its flag.** The fields become private to
   crates/layout/elidex-layout-block/src/lib.rs, where `LayoutInput` is defined; a formatter cannot read one, or
   copy the whole input with struct-update syntax, without going through a method. A field that someone starts to
   read later is recorded by construction (the ruling's reason against dropping fields from a key by hand).
2. **Copying a flagged input into a child's input is a read.** The accessor does not know whether the child will
   use the value, so the copy counts. This over-records where a formatter forwards a value it does not need; the
   count tests show where (§2, R × C). Reads that must stay lazy are made at the point of use: for example
   `AxisSizing` takes the reference and reads it only for a percentage, instead of the caller passing the value in.
3. **The inputs that every layout passes down unchanged lift at the entry.** `scroll_limits`, `viewport` and the
   "wrote a render input" flag travel down or up through every formatter, so rule 2 would flag every box. For
   these, the entry adds a child's flags to its caller's record when the child returns. A scroll container that
   replaces an edge with its own stops that edge's flag there.

**How the record travels (the review, condition 1).** The entry owns a record cell for the duration of one call and
hands the formatter a copy of the request whose *scope* field, `LayoutScope` (NEW), refers to that cell and to the
open pass. A formatter builds a child's input only through a constructor that takes its own input (or the `LayoutEnv`
made from it), so the child's request still refers to the caller's cell when it reaches the entry. The entry then has
both ends: the caller's cell, which it reads from the request, and a fresh cell, which it puts in the copy it hands
down. When the child returns, the entry adds the child's lifted flags (rule 3) to the caller's cell. `reads` in
`LayoutOutcome` is the finished record, for the entry and for tests. Formatters do not build, merge or see cells.

### §5.3 The kept result and the one entry (B3, B5)

`KeptLayouts` (NEW) is a component on the laid-out entity, private to elidex-layout, the crate of the entry. It
holds a bounded list of kept results, `MAX_KEPT` (NEW) = 4 at most. One kept result (an entry) is:

- the values of the compared inputs of the request (the inline-axis group and every flagged input);
- the `InputReads` of the layout;
- the returned `LayoutBox`, with its origin stored relative to the request's offset;
- the two propagated break values of `LayoutOutcome`.

It holds no absolute coordinate, no static position and no break token. Static positions are absolute, and under a
probe no one consumes them: positioned layout runs only in a definitive layout (read for flex and table, `is_cb =
!input.is_probe && …` and `if !input.is_probe`; for the other callers taken from the multicol plan's §4 and its
grep). A layout that read a fragmentainer is not kept, so no kept result has a token.

It is per-entity state that is `Send + Sync` and holds no per-VM handle, so by the Side-store→component rule it is
a component, as D5 of the intrinsic plan asks. It is an output of layout, not a render input. Nothing outside
elidex-layout reads it. It gets a row in BX-0's reader allowlist only if a reader outside layout appears, which
this plan forbids; if it is ever put on a box-only entity it joins BX-1's closed set.

**The entry.** `dispatch_layout_child` does, for a request whose `is_probe` is set and whose scope has an open pass (§5.5):

1. Look at the entity's entries. An entry answers the request when, for the always-compared group and for every
   flag in the entry's `InputReads`, the request's value equals the entry's (f32 by bits).
2. On a hit: translate the kept box to the request's offset, publish it as the entity's own `LayoutBox` through the
   step a miss uses, add the entry's lifted flags to the caller's record, and return the outcome. No formatter runs.
   The published box is not always the returned one: for `position: relative` the entry stores the box with its
   relative offset and returns it without (read, `publish_relative_offset`). A hit does the same, for the entity alone.
3. On a miss: run as today with a fresh record. If the record has no unkeepable flag, store the entry; when the
   four places are taken, the oldest goes.

A definitive request skips steps 1 and 2 and stores nothing.

**Why 4.** After the units of §6 one entity is asked, in one pass: its measuring call; its placing call as a probe
(none with §5.7); as a scroll container, the measuring probe of S1; as an orthogonal or absolutely positioned box,
O1 or A1. A second value of one of these arises when an ancestor is laid out at a second size (§8.3). An eviction
costs one content layout and cannot change a result. The count tests assert that no fixture evicts (§7).

**Formatter-local keeping goes.** Grid keeps the box of G3 in `GridItem`'s `row_measurement` and reuses it in
`measure_in_area` under a hand-written condition (no percentage on the block axis, no subgrid, the same span, and
no assigned block size unless the size is stated). That is a key with fields dropped by hand, the form B1 rules
out, and a second place that decides reuse. The grid unit deletes it; G4 becomes an ordinary request at the entry.

| OO layout idiom [contrast] | ECS form here |
|---|---|
| A cached layout result as a field of a layout object, keyed by its constraints | `KeptLayouts` on the entity; the entry compares the inputs the layout read |
| Dirty bits propagated up a layout tree | Within a pass: no layout writes a render input, and the guard ends the lifetime. Across passes: a version counter (§5.9) |
| A per-formatter "measured size" cache | None: one component, one entry |

### §5.4 What a hit writes, and why the state is the same (B4)

A miss under a probe writes the `LayoutBox` of the entity and of everything below it, at probe positions. A probe
does not write `InlineFlow` or the fragment store and does not lay out positioned descendants (read:
crates/layout/elidex-layout-block/src/inline/reconcile.rs gates the flow write on `!env.is_probe`; the shifter in
crates/layout/elidex-layout-block/src/block/children/shift.rs skips persisted state under a probe).

A hit writes the entity's own `LayoutBox` and nothing below it. Two facts make that enough:

- **During the pass**, the caller of a probe uses the returned box, and reads back at most the entity's own
  stored box (flex reads its items' baselines from the stored boxes after F3). **Obligation K1-a** asks whether any
  code reads a *descendant's* stored box into a size, a baseline or a break decision after a probe. A read of every
  reader at 978424cb5 (a scout, 2026-12-23) found none: flex, grid, the inline packer and multicol's fill read the
  box of a direct child or item laid out earlier in the same call, which a hit has published. Bodies the scout did
  not read to the end are listed in §11; K1's plan closes them.
- **Descendants' positions under a probe are not kept right, and nothing reads them.** The shifters (margin
  collapse, floats, atomics, relative offsets, cell alignment) add a difference to every stored descendant box, also
  under a probe. After a hit the descendants are where an earlier probe left them, so a shift moves them to a place
  that means nothing. The shifters read a position only to write a position. The definitive layout then writes every
  one of these boxes from its own input before its own shifts run.
- **At the end of the pass**, every box the definitive pass lays out has been written by a definitive layout,
  which ran in full, exactly as without the mechanism. So for those entities every component is equal, bit for
  bit, provided each hit returned the size a miss would have (R and P). This needs the last layout of a placed
  entity in a pass to be the definitive one. If a probe came after it, main would end the pass with probe positions,
  and a hit would leave the box and its descendants at different ones. No such site is in §4.1; test S1 checks it.

Entities the definitive pass does not reach (content past multicol's overflow-column cap, for example) hold what
the last probe wrote, with or without the mechanism, and the two leftovers can differ in position. Main has this
class already. Its receiver is `#11-layout-box-retained-after-display-none` (L1), which removes at the end of
`layout_tree` the box of every entity no definitive placement marked; after it the state is equal for every
entity. Until then the state test of §7 compares the placed entities and names this class.

**Position (P).** A kept size is used at another offset. After `#11-block-stack-cursor-absolute-coordinates`
(PM 2745; in code now) block sums, floats, clearance, table row widths and grid areas are computed from distances,
and flex, grid, table and line boxes already are (that plan's class (iii)). What still reads an absolute position:

| Reader | Handling |
|---|---|
| Grid alignment of an overflowing item against a scrollport edge (`place_axis`) | the "scroll edge position" flag: read means not kept (§5.6) |
| Flex and grid container baseline, fallback from the first item's stored box (that plan's class (ii), rows 1 and 2) | position enters by f32 rounding only. Receiver: `#11-flex-grid-baseline-fallback-reads-stored-box` (PM 2745, C, item 1). Until it is fixed a kept size that went through the fallback can differ from a fresh one in the last bits at fractional positions; whole-pixel layouts are exact |
| An orthogonal block container sharing its parent's floats (class (ii), row 4) | the "parent floats" flag |

**Cost of a hit.** At most `MAX_KEPT` kept results to look at, a fixed number of comparisons each, one component write. No subtree walk.
For a tree of n boxes nested d deep the pass costs at most c·n content layouts and at most c·n·m hits, where c is
the constant of §6.2 and m the number of child-layout calls a formatter makes per child (at most 4 today, §4.1).
Neither term has d in it. Alternative (b) would add up to n·d box moves.

### §5.5 Lifetime and invalidation (B2, D5)

B2 splits the condition for using a kept result in two, and so does the design:

- **(i) The read inputs agree** (§5.3). This part does not change if the lifetime is ever widened.
- **(ii) The render inputs of the subtree have not changed since the result was made.** Within a pass this holds
  by structure: layout is the only code that runs on the `EcsDom` during a pass (it holds `&mut EcsDom`), and it
  writes no render input (§5.8). No version is compared and no pass number of layout's own exists.

**D5 as corrected (PM 2752).** D5 of the intrinsic plan said such a value is invalidated "by the existing
rendering-input version". That version is a contract row (dependency-order.md §4, X32 in the PM records) and not
code. At 978424cb5 only its tree part exists: `EcsDom::inclusive_descendants_version`, moved by tree, text,
attribute and slot changes. There is no style version
(`git grep -n -i 'style_version\|style_generation\|rendering_input' -- crates` gives 0 hits; the control
`git grep -n inclusive_descendants_version -- crates` gives hits; the multicol plan's §9 has the list of writers).
The intrinsic plan's D5 is corrected in the same commit as this memo.

**The pass.** `LayoutPass` (NEW) is a guard the layout entries create: `layout_tree`, the paged entry and the
fragmented entries of crates/layout/elidex-layout/src/layout/mod.rs. It holds the `&mut EcsDom` and derefs to it. The
root's input gets a scope that says "a pass is open", and every child's scope comes from its parent's (§5.2). The
entry keeps and answers only when the request's scope says so, which is one field test per call. The guard's `Drop`
removes, with one query, every `KeptLayouts`; it ignores the results, so it cannot panic while unwinding. So:

- a probe made outside a pass (a test that calls a formatter directly) keeps nothing and is never answered;
- after a pass, or an unwind out of one, no entity holds a kept result (§7, case L1);
- a change between two passes can never meet a kept result.

Why the scope is in the input and not a marker component on the root (the review, condition 1): the record needs a way
from parent to child through the input anyway, and one way is enough. The usual objection to a field is that one of
the constructors in five crates drops it and reuse is lost without a sign. K0 closes that: a child's input can only be
built from its parent's, so there is no constructor that can drop it. The scope is not a fact about an entity; it is
the state of one call chain, so it is not a component.

**A debug check, not a rule.** In debug builds the entry may assert, when it answers from an entry, that the
entity's `inclusive_descendants_version` is the one seen when the entry was stored. It is O(1) and sees tree
writes only; it cannot see a style write (the ruling, correction 1). Table fixup's tree writes move that
counter for every ancestor; its style writes do not (read by a scout, §11).

### §5.6 Inputs that cannot be compared: read means not kept (B6)

One rule: **a layout whose record has an unkeepable flag is not kept.** No caller branches on the kind of input.

| Flag | Why it cannot be compared |
|---|---|
| scroll edge position | An absolute position. The result depends on where the box is relative to the edge, and the offset is not an input |
| parent floats | The float context is shared mutable state of the enclosing block formatting context |
| fragmentainer, break token | The result depends on what earlier fragments consumed and on that fragment's size (CSS Break 3 §5.1) |
| subgrid | The parent's track sizes, by reference |
| wrote a render input | Invariant I does not hold for that subtree (§5.8) |

Which of these reach an enclosing box:

- Parent floats, fragmentainer, break token and subgrid stop at the box that created the value: a flex item, a
  grid item, a table cell and an absolutely positioned box get `float_ctx: None`, `fragmentainer: None` and no
  token from their formatter (read: the input literals of F3, F4, T3, T4 and A2). So a float or a fragmented
  block inside an item does not stop the item from being kept.
- Scroll edge position and "wrote a render input" lift (§5.2, rule 3) up to the scroll container or to the root.
  A chain of containers around such a box is not kept and has today's cost (§8.3).

A normal-flow block child that does not establish a block formatting context reads its parent's floats and is
never kept. It is laid out once per layout of its parent, so nothing is lost.

### §5.7 A probe does not place (PM 2763)

Under a probe the placing calls F4, G5 and T4 produce positions no one reads. With the mechanism alone they are
kept and answered, which costs each box a third content layout, and more where an ancestor is stretched: each
ancestor that is measured at one block size and placed at another sends a new cross size down, and every box
below it gets a new placing probe. That is up to one content layout per ancestor (derived, §6.2).

Rule: **a formatter whose own layout is a probe, and which was given no fragmentainer, does not make its placing
calls.** It computes its size from the measuring calls, as it does today. With it every box has exactly a
measuring layout and a definitive layout.

It needs the container's baseline without the placed boxes: flex and grid take their fallback baseline from the
first item's stored box after placement. That is `#11-flex-grid-baseline-fallback-reads-stored-box` (§5.4). So this rule lands per formatter,
after that slot's fix. The plan of each such unit shows by a test that the size and the baseline a probe returns are
equal to those of a layout that places (the review, on O1).

It is not a second mechanism of reuse: it keeps nothing and answers nothing. It deletes work whose output is
discarded.

### §5.8 What enforces "layout writes no render input" (PM 2755; the ruling, correction 1)

Production code under crates/layout that writes a `ComputedStyle` or the tree at 978424cb5 (read; `git grep -n
'insert_one\|\.insert(' -- 'crates/layout/**/*.rs'` with tests excluded, each hit read for the component it writes):

| Writer | Writes | In production | Removed by |
|---|---|---|---|
| `wrap_misparented_table_parts`, called from `dispatch_inner` for block, list-item, flex and grid boxes | wrapper elements and their styles | nothing: the fixup walk has run before layout (BF-2, #1156; the code comment says so) | **the writer-removal PR** |
| `blockify_item_styles` (crates/layout/elidex-layout-grid/src/helpers.rs), called once from `layout_grid` | the item's `display`, when blockifying changes it | nothing on a styled tree: the style pass's `adjust_display` has blockified the children of flex and grid containers | **the writer-removal PR** |
| `save_descendant_styles` / `restore_descendant_styles` (crates/layout/elidex-layout-block/src/helpers.rs) around G1 | every descendant's style, rewritten with the saved value on every G1 | the same values back. Its stated reason, that a flex placement overwrites child widths, is stale: no flex code writes a style (the grep above has no hit in the flex crate). With `blockify_item_styles` gone no style write is left for it to undo, so it has no other reason to exist (read) | **the writer-removal PR** |
| table fixup, crates/layout/elidex-layout-table/src/fixup.rs: a style on the source node and on each anonymous wrapper, and the tree writes of the BX-0 rows W1 to W3 and E1 | styles and tree | inside table layout it can still write | BX-2b |

**The writer-removal PR** is an early part of BX-2b (docs/plans/2026-12-render-constructs-bx2-box-relation.md,
§9), decided by PM 2755. Before deleting, it adds a check that fails if either writer changes a value, runs the
whole test suite with it, and then deletes the writers and the check. The same PR amends the BX-2b row of that memo.

**The standing enforcement.** BX-0's ratchet (`.claude/tools/render_constructs_ratchet.py`, on main since #1080)
counts tree writes in the five rendering paths and does not count style writes. The writer-removal PR extends it
with one more kind in its `produce` section: a production `insert` or `insert_one` under crates/layout that writes
a `ComputedStyle`, and any `&mut ComputedStyle` borrow there. Its allowlist gets exactly the two fixup.rs rows,
with a frozen id that BX-2b deletes. I confirm the PM's choice of the ratchet over a new trip-wire: the ratchet
already parses production code apart from tests, already holds the frozen-row rule, and already has fixup.rs as
its subject, so one tool keeps one list. L1, which landed the tool, has been told by the PM (PM 2763). Limits, stated in the tool's header: it cannot tell the component of an
`insert_one` from the call's text alone, so the unit's plan chooses between classifying every World insert under
crates/layout by hand (17 lines at 978424cb5 by the grep above, tests and benches excluded) and a narrower
lexical rule; and a write through a function outside crates/layout is not seen, as for tree writes today
(`#11-render-tree-write-through-out-of-path-callee`).

**Until BX-2b**, table layout sets the "wrote a render input" flag on its own record, so a table and everything
around it is not kept (§5.6). The table unit removes the flag when BX-2b has removed the writes.

### §5.9 Crossing passes (described only)

`layout_tree` lays the whole tree out on every run. A kept result that survives a pass would let a definitive
layout be skipped too, which needs more than this plan builds. What stays: the record of §5.2 and condition (i).
What is replaced: condition (ii) becomes a comparison of versions, and the guard stops removing. Three pieces are
missing (the ruling):

1. **A style version.** None exists at 978424cb5. BX-2c adds a style generation on the Document, advanced by every
   style pass (the BX-2 plan's §7.3). One generation for the whole document is correct and useless here: any
   style change would discard everything. Useful reuse needs a version per subtree, in the form of
   `inclusive_descendants_version`.
2. **Inputs no ECS version shows**: the font database, the viewport, `scroll_limits`, natural sizes of images.
   Within a pass they are constant. Across passes each goes into the compared values or under a version.
3. **Layout that writes inputs.** Any writer left after BX-2b makes its subtree unkeepable across passes too.

A definitive layout skipped across passes would also need (e) of §5.1 or a subtree move, since its boxes hold
absolute positions.

## §6. Units, order and counts

### §6.1 Units

| Unit | Deliverable | Waits for | Owner |
|---|---|---|---|
| Stack unit | `#11-block-stack-cursor-absolute-coordinates`: sizes from distances (invariant P) | in code (PM 2745) | Layout |
| Entry PR, PR 5 (intrinsic plan) | Flex items measured, not probed: F1 and F2 go | as that plan says; the PM lets both go ahead now (PM 2744) | Layout |
| **Writer-removal PR** | §5.8: the two writers go, after the check; the ratchet of BX-0 counts style writes (a tool L1 landed; PM 2763); the BX-2b row of the BX-2 memo is amended | nothing; it goes after the stack unit (PM 2755) | Layout |
| **K0, the tracked input** | §5.2: flagged inputs behind accessors, `InputReads` returned in `LayoutOutcome`. The scope field and the child constructors. No change of behaviour. It carries the record half of test S2, so the record has a reader from the start. It edits every `LayoutInput` literal in the five crates and their tests | the stack unit and the entry PR, which edit the same literals and signatures | Layout |
| **K1, the kept result** | §5.3 to §5.6: `KeptLayouts`, the guard, the entry. Flex is its first user and needs no code of its own beyond lazy reads. Tests C1 to C4, S1, L1 | K0, directly after it with no other unit between (the review, condition 4); the stack unit, the writer-removal PR, PR 5. Not `#11-layout-box-retained-after-display-none` (§5.4) | Layout |
| **K2, a probe does not place: flex** | §5.7 for flex | K1; `#11-flex-grid-baseline-fallback-reads-stored-box` | Layout |
| PR 4 (intrinsic plan) | Grid items measured: G1 and G2 go | as that plan says. It waits for the writer-removal PR, not for BX-2b: its wait was for the blockify write and the style save and restore (PM 2762) | Layout |
| **K3, grid** | `row_measurement` and its condition deleted (§5.3); the scroll edge flags; subgrid; §5.7 for grid; count tests | K1, PR 4 | Layout |
| BX-2b | the remaining fixup calls go | BF-1, BF-2 (landed) | Layout |
| **K4, tables** | the "wrote a render input" flag goes; §5.7 for tables; count tests | K1, BX-2b | Layout |
| PR 2 (intrinsic plan) | T1 and T2 go | as that plan says | Layout |
| **K5, nested multicol** | no memo: a nested multicol is answered at the entry. Count tests; the multicol plan is rewritten (§8.1) | K1 | Layout |

BX-1 and BX-2c are not prerequisites of any unit. BX-2c supplies piece 1 of §5.9.

### §6.2 Expected content layouts of one box, per unit

Chains of one item per level, all sizes auto. Every number is derived unless marked; "d" means the count grows
with depth as shown. The last three columns are per box and do not depend on depth.

| After | Flex (rows or columns) | Grid | Table cells |
|---|---|---|---|
| main 978424cb5 (measured) | 3^d: 81 at depth 4, 6,561 at depth 8 | 4^d: 256, 65,536 | 4^d: 256, 65,536 |
| stack unit, writer-removal PR, entry PR, K0 | 3^d | 4^d | 4^d |
| PR 5 | 2^d: 16, 256 | 4^d | 4^d |
| K1 | **3** | grows with depth, not kept in full until PR 4 (§4.2) | 4^d (not kept until BX-2b) |
| K2 | **2** | — | — |
| PR 4, K3 | 2 | **2** (3 before §5.7 applies) | 4^d |
| BX-2b, K4 | 2 | 2 | **4** (T1, T2, T3, T4), then **2** after PR 2 |

How the 3 arises: a box N has one content layout per distinct question. Its parent C is laid out as a measuring
probe, as a placing probe and definitively. In each, C measures N with an input that agrees with the first on
everything N read: one content layout, then hits. C's two probes place N as a probe with the same cross size: one
content layout, then a hit. C's definitive layout places N definitively: one. With §5.7 the middle one is not
asked.

Conditions, and what happens outside them:

- **K1 comes after PR 5.** Before PR 5 the probe F1 runs at the container's width. Where items shrink, the
  container itself is laid out at two widths, so each level adds a width and a box at depth k is asked at about k
  widths (derived). That is a count that grows with depth and overruns `MAX_KEPT`. So the order that fixes
  ordinary nested flex pages first is PR 5, then K0 and K1; K1 does not land before PR 5.
- **Stretch at every level, without K2.** Where each container is stretched by a taller sibling, each ancestor
  sends a new cross size down, and a box at depth k gets up to k placing probes (derived). K2 removes them. The
  test of §7, case C3, measures this shape.
- **Percentage block sizes at every level.** Each measuring call then reads the block basis, which differs
  between the parent's measuring and placing layouts. A box at depth k gets up to k + 1 distinct questions
  (derived): linear in depth, not constant. Named in §8.3.
- **A scroll container** adds S1: one more content layout per layout of the container, a constant.
- **Measures are not layouts.** After PR 5 every content layout of a flex container measures its items with the
  intrinsic measure, which recurses without laying out. With a constant number of content layouts per box, the
  innermost box is measured a constant number of times per ancestor: linear in depth (derived). Keeping the
  contributions is D5's original subject and is not in this plan now (PM 2762).

## §7. Tests

Counting tests live in elidex-layout, the crate of the entry, beside `TRACK_TOTAL` in its layout tests. A new
`#[cfg(test)]` thread-local counts content layouts per entity, and one counts evictions. Each test asserts **the
maximum over all entities of the tree** (B7), with the mechanism on and with a `#[cfg(test)]` switch that turns it
off.

| Case | Tree | Expected maximum per box (derived) |
|---|---|---|
| C1 | Flex rows nested 8 deep, one item per level, auto sizes; the same with flex columns | 3 after K1, 2 after K2; off: 2^8 = 256 for the innermost after PR 5. An equality key gives 256 (§4.3) |
| C2 | The same with a second child per level, a one-line block after the nested container | the same |
| C3 | Flex rows nested 6 deep, each with a taller sibling that stretches the nested container | 2 after K2; after K1 alone, the count the test derives level by level |
| C4 | Alternating flex row and block, 16 deep; flex in grid in table cell in flex (after K3 and K4) | 3, then 2 |
| C5 | Grid nested 8 deep (K3); table nested 8 deep (K4) | 2; 4 for cells before PR 2 |
| C6 | Flex rows nested 6 deep with `height: 50%` on every item | at most depth + 1 (§6.2); pinned as the measured shape, not as a target |
| C7 | A grid item that overflows its area inside 4 nested flex rows inside a scroll container | the chain is not kept: the off count. Pins §5.6's lifting |
| C8 | Balanced multicol nested 4 deep, the multicol plan's fixture N(4) (K5) | innermost block 24 (12 in the probe-mode search of its container, 12 in the definitive one), at every depth from 2; off: 12^4 |
| S1 | State: for each of C1 to C5, C7 and C8, two fresh DOMs, mechanism on and off | equal for every entity a definitive layout placed: children, `ComputedStyle`, `LayoutBox`, `InlineFlow`, `InlineClientRects`, `MulticolInfo`, the fragment store. Whole-pixel sizes |
| S2, record half (K0) | One fixture per flag of §5.2 that reads the input and one that does not; the returned `reads` is asserted | the flag is set, or not set. No hit is involved |
| S2, reuse half (K1) | The same fixtures, laid out twice as a probe with only that input changed | a hit when the flag is not read; a content layout when it is; never kept for an unkeepable flag |
| S3 (K1) | A relatively positioned flex item with a baseline, in two nested flex rows, answered from a kept result | its stored box has the relative offset, the returned box does not; both equal the mechanism-off run |
| L1 | Lifetime: a layout pass, then a query; a pass that panics in a test formatter under `catch_unwind`, then a query; a style change between two passes | no entity holds `KeptLayouts`; the second pass's state equals a fresh DOM's |
| L2 | A formatter called directly by a test, twice, with a style change between | no hit |

Every existing layout test is a regression test and must not move: a hit returns the box a miss returns.

Numbers to run on main before K1's code, to confirm the derivations (none was run for this memo): C1 off after
PR 5 (256), C3 and C6 level by level, C8 off (20,736).

## §8. Other plans and slots

### §8.1 The multicol plan

docs/plans/2026-12-multicol-balance-memo.md (on main since #1164, on hold by PM 2744) proposed a remembered search
outcome: a height kept on the container, a marker for the search in progress, a fixed frame for the search, a
report of cut-off fills and a placing pass. **The memo falls away.** A nested balanced multicol becomes a user of
the entry with no code of its own:

- Its container is laid out as a probe in every pass of the enclosing search but the last. `layout_multicol`
  reads neither the fragmentainer nor a break token (§4.2), so those probes agree on what was read, and the first
  answers the rest.
- The last pass of a definitive search lays the nested container out definitively, and it searches again. In that
  search its own children's probes are answered. So a container searches twice per pass, once as a probe and once
  definitively, at any depth; the multicol plan had one search and 11 replays per level.
- The cut-off case, the placing pass and the report are not needed: they protected the state after a hit that
  skipped passes, and here a definitive layout never skips anything (D). The fixed frame is not needed for the
  same reason, and because sizes are position-independent after the stack unit.
- That plan's §1 says "the same inputs"; the rule is "the inputs the layout read" (B1).

Consequence: that plan is rewritten as unit K5's plan, mostly tests (C8, and its cases M3 and M8 as measured
shapes). Its components, its guard, its §5.4 and §5.9 are not built. Its facts about the code (§4, §9) stay valid
and are used here.

### §8.2 Slots

| Slot | Here |
|---|---|
| `#11-nested-flex-grid-items-laid-out-twice` | Received. Closed for flex by K1, for grid by K3. To append: measured 3^d for flex, 4^d for grid (nest-measure-978424cb.md) |
| `#11-nested-table-cells-laid-out-twice` | Received. Closed by K4. To append: measured 4^d |
| `#11-multicol-nested-balance-exponential` | Closed by K5, with no memo |
| `#11-multicol-nested-balance-residual-cost` | Stays, narrower. Percentage heights remain (a new question per trial height). Re-placement at a column break remains: the last pass lays a child out definitively twice, and definitive layouts are not answered. The cut-off shape leaves the slot: nothing is remembered, so it has no extra cost |
| `#11-multicol-fragmentation` | Works against K5. K5 holds because `layout_multicol` reads no fragmentainer and no break token (§4.2), and that is the defect this slot records. When it is fixed, a nested multicol in a trial pass reads the fragmentainer, is not kept (§5.6), and the count of C8 grows with depth again. The plan that fixes it reads the fragmentainer in a form that keeps C8, or names the receiver of the cost. The slot gets the same sentence (PM 2763) |
| `#11-orthogonal-atomic-chain-doubles-layout` | Expected to close with K1: O1 is a probe through the entry, so the second probe of a box with the same read inputs is answered. Not derived level by level here; the count test of the intrinsic plan's case 31(b) decides, and the slot stays with PR 4 until it has run |
| `#11-intrinsic-contribution-producer` | Unchanged. Its D5 is corrected (§5.5) |

### §8.3 Shapes that stay above a constant, each with its receiver

| Shape | Cost | Receiver |
|---|---|---|
| A percentage block size at every level | linear in depth per box | `#11-kept-layout-result-shapes-above-constant` |
| A chain around a box whose layout read a scroll edge position, or around a table before BX-2b | today's, exponential | `#11-kept-layout-result-shapes-above-constant`; K4 for tables |
| A block laid out again at the top of the next column in a definitive pass, at every level | 2^k definitive layouts | `#11-multicol-nested-balance-residual-cost` |
| Subgrid chains | not kept at the subgridded item | `#11-kept-layout-result-shapes-above-constant` |
| Flex or grid before PR 5 or PR 4, with shrinking items | grows with depth | PR 5, PR 4 |

## §9. The boundaries, one by one

| Boundary (the ruling) | Answered in |
|---|---|
| B1 the key is the inputs read, recorded by the layout and returned | §5.2; evidence §4.2 |
| B2 two conditions: read inputs agree; render inputs unchanged | §5.5; enforcement §5.8 |
| B3 no absolute coordinate in the kept value; the choice between moving and walking, with its cost | §5.3 (kept value), §5.1 (b) against (d), §5.4 (cost) |
| B4 ECS state equal on hit and miss | §5.4; test S1 |
| B5 one component, one entry, a stated maximum of entries | §5.3 (`MAX_KEPT` = 4; grid's own kept box deleted) |
| B6 one rule for scrollport edges, parent floats, break token and fragmentainer, subgrid | §5.6 |
| B7 a constant per box, asserted as a maximum; an equality key shown to stay at 2^d | §6.2, §7; §4.3 |
| Crossing passes, piece 1: style version | §5.9 |
| Crossing passes, piece 2: inputs no ECS version shows | §5.9 |
| Crossing passes, piece 3: layout that writes inputs | §5.9, §5.8 |
| Correction 1: the two writers go first; what enforces no style write | §5.8 |
| The review, condition 1: one way for the record and the pass; O(1) per call | §5.2, §5.5 |
| Condition 2: the face with `#11-multicol-fragmentation` | §8.2 |
| Condition 3: a slot ID as receiver | §8.3 |
| Condition 4: K0 carries the record tests; nothing between K0 and K1 | §6.1, §7 (S2) |
| Condition 5: faces with other lanes and memos | §6.1, §5.8 |

No boundary was found that cannot hold against the code. Two points qualify B7: its constant needs §5.7 in the
stretch shape, and the shapes of §8.3 stay above a constant.

## §10. Decisions

### §10.1 Decided

| Decision | By |
|---|---|
| One mechanism for flex, grid, tables and multicol; PM 2711's exclusion of a general mechanism is withdrawn; one pass by default | PM 2744 |
| The boundaries B1 to B7 and the three pieces for crossing passes bind this plan | PM 2752 |
| The intrinsic plan's D5 is corrected: only the tree part of the version exists; a pass-long value relies on layout writing no render input | PM 2752; done in this commit |
| The two layout writers are removed before the mechanism, in a PR that first shows by a check that they write nothing. Order: stack unit, writer-removal PR, then the flex unit. No census gate at the entry | PM 2755; the ruling, correction 1 |
| The detector for `ComputedStyle` writes under crates/layout is an extension of BX-0's ratchet, added in the writer-removal PR, with only the fixup.rs rows allowed until BX-2b | PM (relayed 2026-12-23); confirmed in §5.8 |
| The entry PR and PR 5 go ahead in parallel | PM 2744 |
| PR 4 waits for the writer-removal PR instead of BX-2b; the intrinsic plan's §6 is edited on this branch (was O3) | PM 2762; the edge in dependency-order.md is the architect's |
| The shapes of §8.3 without a slot (percentage block sizes at every level, a chain around a scroll-edge reader, subgrid chains) have one slot, `#11-kept-layout-result-shapes-above-constant` (Owner Layout), registered now, with cases C6 and C7 as its measured shapes (was O4) | PM 2762, amended by PM 2763 |
| Min-content and max-content contributions are not kept now; PR 5's count test records the number of measures (was O5) | PM 2762 |
| The initial value of `min-width` and `min-height` (0 in elidex, `auto` in CSS Sizing 3) goes to `#11-min-size-initial-value-auto`, Owner L1, after PR 5 (was O6) | PM 2762 |
| "A probe does not place" (§5.7) is part of this umbrella: K2, and parts of K3 and K4 (was O1) | PM 2763; the architect agrees |
| `LayoutBox` positions relative to the parent are not in this umbrella. The question comes back when crossing passes is taken up; the read record does not change with it (was O2) | PM 2763; the architect agrees |
| K0 and K1 are two PRs; the ruling's prerequisites of "the flex unit" apply to K1 (was O7) | PM 2763; the architect agrees |

### §10.2 Open

None.

## §11. What was checked, and what was not

Checked at 978424cb5 by reading, on 2026-12-23:

- `dispatch_layout_child`, `dispatch_inner` and `shrink_to_fit_input`
  (crates/layout/elidex-layout/src/layout/mod.rs); `LayoutOutcome`, `UsedAssignment`, `PercentageBasis`,
  `LayoutInput`, `LayoutEnv`, `ScrollLimits` and `ChildLayoutFn` (crates/layout/elidex-layout-block/src/lib.rs).
- The inputs of F1 to F4, G1 to G5, T1 to T4, A1, A2, O1 and S1, at the sites of §4.1; `layout_flex` up to its
  positioned step; `cell_box::assignment` and `fill_rows` (crates/layout/elidex-layout-table/src/cell_box.rs);
  the child input of `stack_block_children` and of `layout_block_inner`.
- The shifter (crates/layout/elidex-layout-block/src/block/children/shift.rs), for alternative (b).
- The style writers of §5.8; `blockify_item_styles` writes only when the value differs.
- The measured numbers are the Layout lane's (nest-measure-978424cb.md); they were not run again. The test that
  produced them, nest-measure.rs.txt, was read: it counts runs of `dispatch_inner` for the innermost block.
- From the multicol plan, relied on and checked again here: `layout_multicol` reads no fragmentainer and no break
  token (the grep of §4.2); the flow write is gated on `!env.is_probe`. Relied on and not checked again: that
  every caller of positioned layout is gated on `!is_probe` (checked here for flex and table only); the list of
  writers of `inclusive_descendants_version`.
- The two claims the ruling marks unverified: the differences of the grid and table pairs are confirmed (§4.2);
  "most ordinary pages do not read the definite block size" is not a count and stays unverified. It is tested by
  C1 to C5 for the fixtures and by G3's site check for pages.

Read by a scout on 2026-12-23 at the same code (the driver checked the relative-offset step and the caption paths):

1. **K1-a:** no reader of a descendant's stored `LayoutBox` into a size, a baseline or a break decision was found
   (§5.4). Not read to the end: `stack_block_children`, `layout_atomic_items`, the inline formatting context's entry
   (inline/mod.rs) and reconcile.rs, the measure of O1, and the flex, grid and table item helpers. K1's plan reads
   them against the allowlist's rows. If one is found, it goes back to the PM and the architect first (PM 2763).
2. Table fixup's `insert_children_before` moves `inclusive_descendants_version` of the parent and every ancestor;
   its style and marker inserts do not.
3. Each caption is laid out at most once per table layout. In a table without cells, a bottom caption is not laid out
   at all: `layout_table` returns before the second caption loop. That is a defect outside this plan (reported to the
   PM).
4. A column child gets the same `depth` in the probe pass, a trial pass and the last pass (`input.depth + 1`).
   `layout_generation` differs in paged media only: `LayoutInput::probe` sets 0, the trial pass passes the input's.
   It is an always-compared input, so there a trial does not hit the probe pass's result: one more content layout.
5. `InlineClientRects` is written and shifted under a probe. The definitive layout rewrites it, as §5.4 needs.
