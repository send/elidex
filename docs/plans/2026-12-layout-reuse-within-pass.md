# Nested formatting contexts: a probe measures, and only a definitive layout places

Layout · umbrella plan, draft 5, 2026-12-23 · PM 2768 (the order is changed: "a probe does not place" first, kept
results later), PM 2767 (tables with a slot among their parts), PM 2786 (acceptance: linear in depth at the
specifications' default styles, exceptions named; it replaces PM 2744's wording) · the
architect accepts the change of order as a stage (PM records,
handoff/architect/reviews/2026-12-layout-reuse-within-pass.md-198b30d2.md, the note after the plan review) · the
boundaries B1 to B7 are in handoff/architect/rulings/2026-12-23-kept-layout-result-boundaries.md ("the ruling") ·
receives slots `#11-nested-flex-grid-items-laid-out-twice` and `#11-nested-table-cells-laid-out-twice` · code read at
main 2b436600b (after #1178, #1181, #1188 and #1192); the multicol fill at #1193 (e09df8cf9, merged after it).

**What draft 5 changes** (the plan review of draft 4: PM records, handoff/layout/reuse-plan-review-78d38ec51.md and
reuse-plan-review-78d38ec51-axes23.md). The baseline mark is stated once, as a rule of four points (§5.2): a request
has the mark exactly when its sender reads the returned baseline; draft 4's cases (i) to (iii) are one test, "final
at measuring"; its second probe is the item's placing call made under the probe. The bool, the exception E8 and its
receiver are as the PM and the architect accepted them (PM 2786). The statements about the code follow main after
#1178, #1181, #1188, #1192 and #1193.

Draft 2 (662f785d2) put a kept layout result at the centre. Its plan review found 16 defects, 8 of them in the kept
result, and observed that two rules without any kept state already give a count linear in depth. Drafts 3 to 5 are
built on those two rules. The kept result stays as one section (§8) with the condition for opening it.

"Read" marks a fact taken from the source. "Measured" marks a number someone ran; its source is named. "Derived" marks
a number worked out and not run. "Model" marks a number that a script reproducing the call structure gave (PM
records, handoff/layout/reuse-count-model.py: 96 checks, among them the six measured numbers of main as controls).
No cargo command was run for this memo.

Words: a **content layout** of a box is one run of its formatter over its children (one run of `dispatch_inner`). A
**probe** is a layout whose input has `is_probe` set: its caller uses the returned box, and nothing it wrote survives
the pass. A **definitive** layout is one that is not a probe. A formatter's **measuring call** is the probe it sends
to learn an item's size; its **placing call** is the later layout of the same item at its final position. A
**measure** is one call of the intrinsic measure for a box (`compute_intrinsic_sizes` and its siblings): it returns
min-content and max-content sizes and lays nothing out. The **entry** is `dispatch_layout_child`; it picks the
formatter by the one classification `formatting_context`, and a formatter reaches other boxes through one value,
`FormattingDispatch` (their layout and their content measure). The **formatter
depth** of a box is the number of flex, grid and table containers among its ancestors. A **column run** is one call
of `stack_block_children` by a multicol's fill: the content of one column. K0, K1 and K2 name this umbrella's
units; the cells K1 to K8 of the BX-2 plan are always written with that plan's name.

## §1. The two rules and the bound

**The defect (measured, handoff/layout/nest-measure-978424cb.md).** With all sizes auto, the innermost box of d
nested flex containers has 3^d content layouts (81 at depth 4, 6,561 at depth 8, about 1 s per layout pass), and of d
nested grids or tables 4^d (256 and 65,536, about 11 s).

**The rules.**

- **R1. A probe does not place its children.** A formatter whose own layout is a probe makes its measuring calls and
  returns its size and baseline. It does not make its placing calls.
- **R2. One layout of a container sends at most one probe to the same child.**

**The bound (derived; checked by the PM and by the architect; model).** Let p(k) be the number of probes of a box at
formatter depth k. Its container is laid out p(k−1) times as a probe and once definitively. Each of those sends one
probe (R2); only the definitive one also places, and a container that is itself a probe sends nothing more (R1). So

    p(k) = p(k−1) + 1,  p(0) = 0   →   k probes and 1 definitive layout: k + 1 content layouts.

A block container between two formatters lays each child out once per layout of its own and adds nothing. With two
probes per child the recurrence is p(k) = 2·p(k−1) + 2, which is 2^(k+1) − 2: still exponential (model: 510 at depth
8, 131,070 at depth 16). R2 is what makes R1 enough.

**Measures are quadratic (derived, as the architect derived it; model).** After the intrinsic plan's PRs, each
content layout of a container measures each item once, and a measure visits every box below. A container at
formatter depth j has j + 1 content layouts, so a box at depth k is measured Σ_{j=0}^{k−1} (j + 1) = k(k+1)/2 times:
36 at depth 8, 136 at depth 16, 300 at depth 24. A measure visit is cheaper than a content layout, but there are more
of them: in a 24-deep chain 2,600 visits against 325 content layouts.

**Acceptance of this stage (PM 2786, PM 2768).** For a nest of flex, grid and tables at the specifications'
default styles, the content layouts of a box are linear in its formatter depth: depth + 1 (a positioned box with an
auto block size has 2 at any depth, §5.1). The exceptions are named in §5.3, each with its count; one of them, E8,
is reached by baseline alignment that an author sets. For tables "default" includes the two user-agent rules for
cells (HTML §15.3.8; in the sheet since #1181). Measures are c·k(k+1)/2 outside the same exceptions, where c is the number
of measures a container's layout makes per item (1 in the model; each unit's plan states its own). Every unit's
tests count both (§7). "A constant number per box" (B7 of the ruling) is not withdrawn: it is the target of K0/K1
(§8).

R1 and R2 are engine-defined: no specification says how often a box is laid out or what a discarded layout may
skip. So are the frames and `ProbeKind` (NEW) of §5.4, the baseline mark (NEW) of §5.2, the entry's two layouts of a
scroll container and grid's `row_measurement`. The specifications decide only what a probe must return (§3). The
ECS ground: what a probe writes to components is overwritten or discarded, so R1 removes writes that no system
reads; R2 and the mark are facts of one call, carried in the request and counted in a frame, so neither is a
component and nothing new is kept on an entity.

**The order in one line (§6).** PR 5 → the flex baseline fix → K2 (flex); PR 4 → K2 (grid); PR 2 → K2 (tables).
"K2" names the unit that applies R1 and R2 to one formatter. K0/K1, the kept result, is not built now. A multicol
has no K2 unit: it has no measuring and placing pair for R1 to separate, so R1 and N do not bound it, and its cost
is its number of column runs (§5.3, E4).

Not in scope: a kept layout result or kept contributions (§8; PM 2762 for contributions); `LayoutBox` positions
relative to the parent (PM 2763); reuse across passes; a cap on depth or on the passes of a search, which would
change results (PM 2711, kept by the ruling).

## §2. Coupled invariants

The work crosses every formatter, the probe flag, baselines and fragmentation. Five invariants hold at once.

- **N — A probe does not place** (R1). Two exceptions: a probe that was given a fragmentainer (§5.3, E5), and the
  baseline call: a probe that owes a baseline places a source of it whose measuring request was not final (§5.2).
- **O — One probe per child per container layout** (R2), outside the exceptions named in §5.3. Asserted at the entry
  in debug builds, in a frame per content layout and per column run (§5.4).
- **E — A probe answers as a placing layout would.** The size, the baseline where the request's mark asks for it, and the propagated break values a probe
  returns equal those of the same layout with its placing calls made (§5.6). This is what lets a caller use a probe
  that did not place.
- **D — A definitive layout ends with its children laid out definitively.** No formatter returns from a definitive
  layout having laid a child out only as a probe (§5.5). With N, a child left on a probe has descendants that were
  never placed. Asserted in the same frame as O; for a multicol the definitive requests are those of its last fill
  (§5.4).
- **S — The state after a pass is the state without R1.** Every component of every entity a definitive layout placed
  is equal, bit for bit, with R1 on and off: a definitive layout runs exactly as before, and what a probe wrote is
  overwritten by it (§7, case S1).

| Pair | Required intersection |
|---|---|
| N × O | Neither is enough alone: N with two probes per child is 2^(k+1) − 2; O without N is 2^k (§1, §4.2). |
| N × E | What a formatter computes after its placing calls and returns (a fallback baseline read from a placed item's stored box, static positions, break values) must come from the measuring calls, from position arithmetic that needs no placing, or from a baseline call (§5.2); or the probe must place (E5). §5.6 lists them per formatter. |
| N × D | Before R1 a definitive layout that ended on a probe left boxes at probe positions with their descendants placed. After R1 the descendants are not placed at all. D's known defects were fixed before any K2 (#1193, §5.5). |
| N × S | A probe writes fewer `LayoutBox`es than before, all of them overwritten by the definitive layout. Entities the definitive pass does not reach hold what the last probe wrote, with or without R1; that class exists on main and has its receiver (§5.5). |
| O × E | A baseline that is owed comes from a request that gives the item what its placing call will: the one measuring request where that is final, else the baseline call, a named kind counted apart (§5.2, E8). Reading the stored box of an item this call never laid out is the defect of §5.2. |
| O × D | The placing call of a definitive container is not a probe and does not count against O. |
| E × D, E × S, D × S, O × S | None beyond the above. |

## §3. Spec coverage map

The skeleton is from `.claude/tools/webref coverage-map`; quoted prose is from `.claude/tools/webref body`. No
specification says how often an engine lays a box out. The rows are the steps that make a formatter lay an item out
more than once, or that a probe must reproduce without placing.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS FLEXBOX 1 §9.2 Line Length Determination | "size the item into the available space using its used flex basis in place of its main size … If a cross size is needed to determine the main size (e.g. when the flex item’s main size is in its block axis …) and the flex item’s cross size is auto and not definite, in this calculation use fit-content as the flex item’s cross size" | the flex base size. For a main size on the inline axis it is a measure (PR 5); on the block axis it needs a layout, at the fit-content cross size (§5.1) | `collect_flex_items` | ✗ (PR 5 of the intrinsic plan) | yes |
| CSS FLEXBOX 1 §4.5 Automatic Minimum Size of Flex Items | "the used value of a main axis automatic minimum size on a flex item whose computed overflow value is non-scrollable is its content-based minimum size" | the 1px probe; runs only where the minimum is `auto` and `overflow` is `visible` (read), so `overflow: clip`, which is non-scrollable, is left out: a defect against the specification, PR 5's (intrinsic plan §8) | `compute_automatic_minimum` | ✗ (PR 5) | yes |
| CSS FLEXBOX 1 §9.7 Resolving Flexible Lengths | the used main sizes | no layout; a probe runs it in full | `resolve_flexible_lengths` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | "Determine the hypothetical cross size of each item by performing layout as if it were an in-flow block-level box with the used main size and the given available space, treating auto as fit-content" | the measuring call; skipped where the item has a stated cross size (engine-defined shortcut, read). The used main size is an input of the question (§5.1). In a column an item that is not stretched is asked with `FitTarget::FitContent`, which the entry resolves by one content measure (#1192, read) | `layout_items_cross` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | "If the flex item’s cross size changed as a result, redo layout for its contents, treating this used size as its definite cross size so that percentage-sized children can be resolved" | the placing call: a different question from the measuring call. Under R1 only a definitive container asks it | `relayout_item_at_position` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | step 4: "If any flex items have visibility: collapse, note the cross size of the line they’re in as the item’s strut size, and restart layout from the beginning" | the second round is not built: a collapsed item is flagged and takes part in one round (read). If it is built, a round repeats the measuring calls and gets a `ProbeKind` with its count | `collect_flex_items` | ✗ (slot `#11-flex-collapsed-item-strut-second-round`, PM 2794) | yes |
| CSS FLEXBOX 1 §9.8 Definite and Indefinite Sizes | item 1: "If the flex container has a definite main size, then the post-flexing main sizes of its flex items are treated as definite"; item 3: "If a single-line flex container has a definite cross size, the automatic preferred outer cross size of any stretched flex items is the flex container’s inner cross size (clamped to the flex item’s min and max cross size) and is considered definite" | item 1: why an item's inputs differ between two layouts of its container (a column measured at auto height, then placed at a stretched height). Item 3: a cross size known before measuring (§5.1, §5.2) | `relayout_item_at_position` | ✓ | yes |
| CSS FLEXBOX 1 §8.5 Flex Container Baselines | main-axis set (the container's inline axis is its main axis): the shared baseline of the items of the startmost line that take part in first baseline alignment; otherwise of those that "participate in last baseline alignment along the main axis" (step 2); otherwise "if any flex items in the startmost flex line have a baseline set along the main axis, take the baseline set from the first such flex item in order-modified document order"; otherwise synthesized from the startmost item. Cross-axis set (a column): "generated from the alignment baseline of the startmost/endmost flex item", synthesized from its border edges if it has none. Last baselines likewise | the container's baseline. Today: the first item's stored box after placing, with no synthesis, no regard to `order` and no last baseline (§5.2) | `layout_flex` | ✗ (the baseline fix) | yes |
| CSS GRID 2 §12 Grid Layout Algorithm | step 4: "Lay out the grid items into their respective containing blocks. Each grid area’s width and height are considered definite for this purpose" | the placing call | `position_items` | ✓ | yes |
| CSS GRID 2 §12.1 Grid Sizing Algorithm | step 2: "To find the inline-axis available space for any items whose block-axis size contributions require it, use the grid column sizes calculated in the previous step" | the measuring call for rows | `row_contributions` | ✓ | yes |
| CSS GRID 2 §12.1 Grid Sizing Algorithm | step 3: "if the min-content contribution of any grid item has changed based on the row sizes and alignment calculated in step 2, re-resolve the sizes of the grid columns … (once only)"; step 4: "if the min-content contribution of any grid item has changed based on the column sizes and alignment calculated in step 3, re-resolve the sizes of the grid rows … (once only)" | not built: `layout_grid` sizes columns, then rows, once (read). When built, step 4 measures the changed items a second time (§5.3, E3) | `layout_grid` | ✗ (PR 4's plan says where the block extent is got) | yes |
| CSS GRID 2 §12.5 Resolve Intrinsic Track Sizes | column contributions | the two width probes | `measure_item_content` | ✗ (PR 4) | yes |
| CSS GRID 2 §11.6 Grid Container Baselines | "If any grid items intersecting the first (block-start–most) non-empty track participate in first baseline alignment along the relevant axis, generate a baseline set from their shared alignment baseline …, after alignment has been performed"; otherwise, "if any grid items intersecting that track participate in last baseline alignment along the relevant axis, generate from that alignment baseline"; otherwise "take the baseline set from the first such grid item in grid order"; otherwise synthesized from the first item. An item that spans tracks counts only if its span starts in that track | the container's baseline. Today: row index 0 (not the first non-empty track), the stored box after placing, no synthesis (§5.2) | `position_items` | ✗ (the baseline fix, grid part) | yes |
| CSS TABLES 3 §3.8.2 Computing Cell Measures | min-content and max-content width of a cell | the two width probes | `compute_column_widths` | ✗ (PR 2) | yes |
| CSS TABLES 3 §3.10.2 Row layout (first pass) | "cell heights are considered auto, their width … is forced to the widths and inner spacings of the columns they span" | the measuring call | `layout_table`, first cell loop | ✓ | yes |
| CSS TABLES 3 §3.10.2 Row layout (first pass) | "descendants of table cells whose height depends on percentages of their parent cell’s height … are considered to have an auto height if they have overflow set to visible, clip, or hidden or if they are replaced elements, and a 0px height if they have not" | **a defect against the specification**: the first loop gives the cell the table's stated height as its percentage basis, so a cell with a percentage height is definite and its percentage children resolve (read; §9.3). A stated length is no part of the defect: the cell is laid out at auto height, and the length enters the row's height at the end of the same section ("the largest height specified on cells that span this row only") | `layout_table`, first cell loop | ✗ (slot of its own, §9.3) | yes |
| CSS TABLES 3 §3.10.3 Row layout (second pass) | "a second row layout pass will be performed, if necessary, to assign the correct minimum height to table rows, by taking percentages used in rows/cells specified height into account … it is not required to relayout the content of table-cells to compute the new row minimum height" | no layout of a cell. Only a percentage height of a row or cell waits for this pass | `layout_table`, row heights | ✗ (the same slot, §9.3) | yes |
| CSS TABLES 3 §3.10.2 Row layout (first pass) | "cells spanning multiple rows are considered having a height of 0px (but their correct baseline)"; "The maximum distance between the top of the cell box and the baseline over all cells that have 'vertical-align: baseline' is used to set the baseline of the row. If a row doesn’t have any cell that has 'vertical-align: baseline', the baseline of that row is the bottom content edge of the lowest cell in the row"; "Other values do not apply to cells; the cell is aligned at the baseline instead" | a row's height depends on its baseline cells, so the table marks them on T3 (§5.2). Built since #1181 (read): the spanning cell's baseline, and the lowest content edge. One difference is left: a cell with another value is offset by the row's baseline without feeding it (read) | `layout_table`, row baselines | ✗ (L1's table unit, with `#11-table-cell-set-height-content-alignment`, PM 2794) | yes |
| HTML §15.3.8 Tables | "thead, tbody, tfoot, table > tr { vertical-align: middle; }" and "tr, td, th { vertical-align: inherit; }" | both rules are in the user-agent sheet since #1181 (read, crates/css/elidex-style/src/ua.rs), so an ordinary cell is `middle` and not a reader of its content's baseline | the user-agent sheet | ✓ | no |
| CSS TABLES 3 §3.10.6 Table-cell content layout (second pass) | "Once table-height distribution has concluded … the content of table-cells which contained descendants whose percentage heights were ignored or treated as 0px by the first-pass row layout rules … must undergo a second layout pass"; a user agent may instead "perform this second layout pass on table-cell content in all cases" | the placing call (always made, read) | `layout_table`, second cell loop | ✓ | yes |
| CSS MULTICOL 1 §7.1 Column Balancing: the column-fill property | `balance`: "Balance content equally between columns, as far as possible". §7 says a user agent "should try to minimize variations in column height"; neither gives a method, so the search is engine-defined | a probe, up to 10 trial fills and a last fill, each of one or more column runs (§5.3, E4). `auto`, "fill columns sequentially", is the last fill alone | `fill_columns_balanced` | ✓ | yes |
| CSS POSITION 3 §4.1 Automatic Sizes of Absolutely-Positioned Boxes | the automatic size is the stretch-fit size where the self-alignment is `stretch`, or `normal` on a non-replaced box that is not a table wrapper, and no inset in that axis is auto; "Otherwise Its automatic size is its fit-content size". In both cases, "if the box has an aspect-ratio, then an automatic size in the ratio-dependent axis is instead resolved as a max-content size" | the fit-content case on the block axis needs the content's extent: A1, the box's one probe, then A2, the placing call (§5.1). A1 runs wherever the block size is auto (read) | `layout_absolutely_positioned` | ✓ | yes |
| CSS FLEXBOX 1 §10 Fragmenting Flex Layout | "Flex containers can break across pages between items, between lines of items (in multi-line mode), and inside items"; "The exact layout of a fragmented flex container is not defined in this level" | the code finds the break from the placed items, which is why a probe that was given a fragmentainer places (§5.3, E5; engine-defined). Grid and tables likewise (CSS Grid 2 §13 Fragmenting Grid Layout, CSS Tables 3 §6 Fragmentation; headings looked up, bodies not read) | `compute_flex_fragmentation` | ✓ | no |
| CSS BREAK 3 §4.3 Forced Breaks | "A forced break occurs at a class A break point if, among the break-after properties specified on or propagated to the earlier sibling box and the break-before properties specified on or propagated to the later sibling box there is at least one with a forced break value" | the break is taken once: a resumed fragment places the child its break token names (#1193; before it the break repeated at that child, §5.5) | `stack_block_children` | ✓ | yes |
| CSS WRITING MODES 4 §7.3.1 Available Space in Orthogonal Flows | the block extent of an orthogonal box | a probe sent by the measure, outside R2's count (§5.3, E6) | `orthogonal_extent` | ✓ | yes |

**Breadth**: K=8 specs, M=25 entries over 20 sections (verified 2026-12-23: `.claude/tools/webref coverage-map`
with 16 of the sections reports "split default" at K≥6; the other headings by `.claude/tools/webref heading`). **Split decision**: split. This memo is the umbrella;
§6 cuts the work into units, each with its own plan and `/elidex-plan-review`.

### §3.1 User-input touch audit

- Page CSS controls nesting depth, `display` and sizes, so it controls the cost. This stage lowers the cost of
  nesting from exponential to linear in depth for layouts and quadratic for measures.
- A page can still build the shapes of §5.3 and §9.2. Each has a count and a receiver.
- Adjacent code: `MAX_LAYOUT_DEPTH` (1000) is unchanged. No new state is kept, so nothing new can grow with page
  content.
- No new input reaches the engine.

## §4. Evidence

### §4.1 Where a box is laid out more than once

Read at 978424cb5 for draft 2 and checked again at main 2b436600b (the functions named below, each call line). In
production every child layout goes through `dispatch_layout_child` (crates/layout/elidex-layout/src/layout/mod.rs).

| Id | Site | What it asks | Runs when |
|---|---|---|---|
| F1 | flex, `collect_flex_items` (crates/layout/elidex-layout-flex/src/helpers.rs) | the item's main size, by a probe at the container's width (1e6 for `flex-basis: content`) | the flex basis does not resolve |
| F2 | flex, `compute_automatic_minimum` (same file) | the min-content main size, by a probe at 1px | the minimum main size is `auto` and overflow is `visible` |
| F3 | flex, `layout_items_cross` (crates/layout/elidex-layout-flex/src/algo.rs) | the cross size at the used main size (the measuring call); in a column, for an item that is not stretched, at its fit-content width (`FitTarget::FitContent`: the entry measures the content once, #1192) | the item has no stated cross size |
| F4 | flex, `relayout_item_at_position` (same file) | the placing call | always |
| G1, G2 | grid, `measure_item_content` (crates/layout/elidex-layout-grid/src/helpers.rs) | the size at 1px and at the container's inline size | always; three times in a grid with a subgridded item |
| G3 | grid, `row_contributions` (same file) | the block size in the column span (the measuring call) | always; three times likewise |
| G4 | grid, `measure_in_area` (crates/layout/elidex-layout-grid/src/position.rs) | the item in its area, before alignment | for an item `start_input` rejects, or one aligned on a baseline; and only if the box kept from G3 fails a hand-written test (§5.3, E2) |
| G5 | grid, `position_items` (same file) | the placing call | always |
| T1, T2 | table, `compute_column_widths` (crates/layout/elidex-layout-table/src/helpers.rs) | the cell's width at 1px and at `f32::MAX / 4` | `table-layout: auto` |
| T3 | table, `layout_table`, first cell loop (crates/layout/elidex-layout-table/src/lib.rs) | the cell's height at its column width (the measuring call) | always |
| T4 | table, `layout_table`, second cell loop (same file) | the placing call | always |
| M1 | multicol, `probe_total_height` (crates/layout/elidex-layout-multicol/src/fill.rs) | the content's unconstrained height | a balanced fill |
| M2 | multicol, trial fills of `fill_columns_balanced` (same file) | whether the content fits a trial height; up to `MAX_BALANCE_ITERATIONS` = 10 fills (the search stops when its range is under 1px), each of at most columns + 1 column runs | a balanced fill |
| M3 | multicol, last fill (same file) | the placing fill: one column run per column used, up to `MAX_OVERFLOW_COLUMNS` | every balanced fill, also one whose content has no height (#1193, §5.5); with `column-fill: auto` and a definite height it is the only fill (read, `layout_multicol`) |
| A1 | absolutely positioned box, `layout_absolutely_positioned` (crates/layout/elidex-layout-block/src/positioned/layout.rs) | the content's block size | the block size is auto |
| A2 | the same function, second call | the placing call | always |
| S1 | scroll container, `dispatch_layout_child` (engine-defined; no specification asks for it) | the padding box, to set the scrollport edges (`scroll_limits.measuring`) | a scroll container, where the layout above it is not already measuring |
| O1 | orthogonal box, `orthogonal_extent` (crates/layout/elidex-layout-block/src/intrinsic/mod.rs) | its extent on the parent's inline axis, by a probe | a measure reaches an orthogonal child, where the "no probe" mark is off |

Laid out once per layout of their parent: a block child, a float, an atomic inline, a multicol spanner, a table
caption. A child of a column is laid out once per column run it is in (read: each run calls
`stack_block_children` over the children from the break token on), so a child that continues across n columns has
n layouts per fill, and one that does not fit at the end of a column is laid out there and again in the next run
(the plan review's reading). A float or an atomic inline inside it has one per layout of its parent.

F2 did not run in the measurement: it needs a minimum of `auto`, and elidex's initial `min-width` is 0, a defect
against CSS Sizing 3 §3.1.2 (Minimum Size Properties: initial value `auto`) with receiver
`#11-min-size-initial-value-auto` (Owner L1, after PR 5; PM 2762).

### §4.2 The counts, by stage (model, with main as control)

Chains of one item per level, all sizes auto; the number is the content layouts of the innermost box.

| Stage | Flex | Grid | Tables | Flex and block alternating |
|---|---|---|---|---|
| main (measured; the model gives the same) | 3^d: 81, 6,561 | 4^d: 256, 65,536 | 4^d: 256, 65,536 | 3^(d/2): 9, 81, 729 |
| the width probes gone (PR 5, PR 4, PR 2), no R1 | 2^d: 16, 256, 65,536 | 2^d | 2^d | 2^(d/2) |
| R1 before the width probes are gone (this row counts probes, not layouts) | F1 and F3: 2^(k+1) − 2 | 3 probes per layout: exponential | 3 probes per layout: 120 at depth 4, 9,840 at depth 8 | — |
| R1 and R2 (after each formatter's K2), default styles | d + 1: 5, 9, 17, 25 | d + 1 | d + 1 | d/2 + 1 |
| the same with baseline alignment alternating with default stretch (E8; depth 4, 8, 16, 24) | a default row in a baseline row, the baseline row outermost: 10, 46, 766, 12,286 | with flex and baseline cells, at depth 6, 12, 24: 13, 121, 9,841 | nested tables alone d + 1; a cell > default row chain at depth 6, 12, 24: 22, 190, 12,286 | — |

The third row is why each K2 comes after its formatter's intrinsic PR: R1 alone does not give the bound while a
container still sends two or three probes.

Measures, after K2: k(k+1)/2 for the box at formatter depth k (10, 36, 136, 300 at depth 4, 8, 16, 24), for flex,
grid, tables and mixes alike (model), outside the exceptions of §5.3, which raise measures as they raise layouts
(§7, C4 and C5).

### §4.3 Why not the kept result first

Draft 2's order built the kept result (K0, K1) and added R1 as K2. The plan review showed that the kept result needs
eight corrections before it is sound (the rows F1 to F7 and F16 of §8.1), and that K1 without R1 is exponential in the
stretch shape. R1 and R2 keep no state, so none of those apply. R1 is part of the final form in either order (PM
2763). So R1 goes first, and the kept result is decided on measurements (§8.2).

## §5. Design

### §5.1 Which probe is the one probe

| Formatter | The one probe | Holds after | What is left to settle |
|---|---|---|---|
| Flex, main axis on the item's inline axis (a row in horizontal writing) | F3 | PR 5, which replaces F1 and F2 by the measure | nothing. Where the stretched size is known before measuring (Flexbox §9.8 item 3), the one request can be made at that size (§5.2) |
| Flex, main axis on the item's block axis (a column in horizontal writing) | F1: the item's main size is a block extent, which only a layout gives | PR 5's plan, which must settle three things: (a) F1 stays for an item whose basis does not resolve, made at the item's cross size: stated; or, for a stretched item of a single-line container with a definite cross size, the container's inner cross size less the item's cross margins, clamped by the item's minimum and maximum (Flexbox §9.8 item 3 gives the outer size; it is definite, and in a horizontal writing mode always known, since a column's cross size is the width of its content box, #1192); else fit-content, by the `FitTarget::FitContent` request that F3 makes since #1192 and the entry resolves with one content measure (Flexbox §9.2). Today F1 is made at the container's width (read); (b) F3 goes where the item's inline size does not depend on its block size: the hypothetical cross size is then on the inline axis, stated or fit-content, and the measure gives it (Flexbox §9.4, "treating auto as fit-content"). §9.4 asks for it "with the used main size", so an item whose inline size depends on its block size (a preferred aspect ratio, a replaced item, a wrapped column flex container, an orthogonal flow, a multicol) keeps F3 at the used main size and has two probes, counted in E1; (c) F2's block-axis minimum comes from the same F1 layout or from a rule the plan states, not from a second probe | if PR 5 leaves F1 and F3 both, a column is 2^(k+1) − 2 and K2 (flex) does not land for columns |
| Flex, an item this call has not laid out, whose baseline is needed | one layout for the baseline (§5.2) | the baseline fix | — |
| Grid | G3 | PR 4, which replaces G1 and G2 | G4 (§5.3, E2); the subgrid passes (E3) |
| Tables | T3 | PR 2, which replaces T1 and T2 | the first-pass percentage rule is a separate defect (§9.3). K2 (tables)'s plan also reads whether collapsed borders (CSS Tables 3 §3.7) make a second layout of a cell; not read here |
| Absolutely positioned box | A1 | now | positioned layout runs only in a definitive layout of the containing block's owner (read for flex, grid and table: `is_cb = !input.is_probe && …`), so a positioned box gets 1 probe and 1 definitive layout whatever its depth (at depth 0 that is one above depth + 1) |
| Block container, float, atomic inline, caption | none: one layout per layout of the parent, a probe when the parent is one | now | — |

### §5.2 Baselines: the fix before K2, and the mark

Two reads of a stored box stand in the way (read, crates/layout/elidex-layout-flex/src/baseline.rs and lib.rs):

1. `read_item_baselines` reads the stored `LayoutBox` of every baseline-aligned item after `layout_items_cross`. An
   item with a stated cross size was skipped there, so the box read is one this call never wrote: the leftover of an
   earlier layout, at another size, or none. That is a defect on main (F1 of the review of draft 2).
2. The container's own baseline, when no item is baseline-aligned, is read from the first item's stored box after
   the placing calls, as that box's absolute position minus the container's origin. Under R1 a probe has not placed
   that box. Grid has the same read in `position_items` (read).

**The fix.** Baselines come from boxes this call was returned, never from a stored box. The container's baseline is
the item's baseline plus the item's offset on the container's block axis, which is arithmetic on sizes:
`position_items` is split into a step that computes every item's position, which a probe runs too, and the placing
calls. For a row the offset is the cross position; for a column the main position, with the margins, border and
padding before it. Which item gives the baseline follows Flexbox §8.5 and Grid §11.6 (§3); the fix's plan closes or
names the differences of the code (the first item, not the first with a baseline set; no synthesis; no regard to
`order`; row index 0, not the first non-empty track; no last baselines). A relatively positioned first item moves
its container's baseline today, since the stored position includes the relative offset (the plan review's reading);
after the fix it does not: a change of result, with its test.

**The rule** (engine-defined). What this plan says about baselines elsewhere follows from these four points.

1. **Who owes one.** A definitive layout returns the baseline of its box, from the boxes its placing calls
   returned. A probe owes a baseline only when its request has **the mark**: one bool (NEW) in `LayoutInput`, the
   only new field. What an unmarked probe returns in that place cannot be read as a baseline: the read fails, in the
   form the first K2's plan chooses (the architect, on draft 4).
2. **Who sets the mark.** A request has the mark exactly when its sender reads the baseline of the box that request
   returns. A sender reads for its own size or for a position, which style decides (first table), or because it
   owes a baseline itself: that makes it a reader of its **sources**, the children its baseline can come from
   (second table). This is all there is to forwarding: no layout copies its own mark to a child. The rule is the
   same for every request: a measuring call, a block's one request to a child, a placing call made under a probe
   (E5, E9; a definitive placing call always answers). The entry's measuring layout of a scroll container (S1)
   clears the mark: its caller reads the padding box only.
3. **Which answer counts.** A source's answer counts only from a request that gives it what its placing call will:
   sizes, their definiteness, the percentage basis. Flexbox §8.5 and Grid §11.6 take the baseline after Flexbox
   §9.4's "redo layout for its contents" and Grid §12 step 4. Style decides, before measuring, between two cases.
   **Final at measuring**: nothing after the measuring call changes what the item is given, or what it will be
   given is known before; the one measuring request is made so and has the mark. **Not final**: the measuring call
   goes without the mark, and after sizing the layout makes **the baseline call**: the item's placing call, made
   under the probe, with the mark (the placing call's input with `is_probe` set; a `ProbeKind`). It is made whether
   or not the size changed. Example: row A holds a row B (`align-items: center`, content 20px tall) and a 100px
   sibling; B's baseline is near 15 measured and near 55 stretched.
4. **In which order.** Whether an item has a baseline is known only from its answer. The first source is asked as
   point 3 says. Each later one is asked only when every source before it answered "none", by a baseline call. So a
   child gets at most one baseline call per layout of its container. With no answer at all the baseline is
   synthesized from the first source's border edges at its final size, which needs no layout. A block container
   lays its children out in order anyway: it marks each in-flow child's request until one has answered, as the code
   reads them today (`stack_block_children`, read), and makes no baseline call.

**Who reads a child's baseline for its size or for a position** (read at main 2b436600b):

| Sender | Marks | The read is for |
|---|---|---|
| a flex row | each baseline-aligned item without an auto cross margin (`compute_line_baselines`; nothing in a column) | its size (`compute_line_cross_sizes`). Such an item is not stretched, so its measuring request is final; one with a stated cross size is not measured (F3 is skipped), and its one request is made with the placing input |
| a table | every cell whose `vertical-align` is not `top`, `middle` or `bottom`, on T3 | its size, for `baseline` cells: the row grows to hold what lies above and below its baseline, and a cell that spans rows counts with its baseline alone (#1181); a position, for the other values (§3). T3 is final: the row's baseline is defined in Tables §3.10.2, the first pass |
| a grid | each item baseline-aligned on either axis (`align-self`, `justify-self`) that spans one track on it, on G4 (`measure_in_area`) | a position only, in the code: the tracks are sized before. By CSS Grid 2 §12.5 step 1 it is the size too, for tracks with an intrinsic sizing function ("Shim baseline-aligned items so their intrinsic size contributions reflect their baseline alignment"): slot `#11-grid-track-sizing-ignores-baseline-shims`, not K2 (grid)'s. Once built, such a grid reads in every layout and is one of E8's senders. Until then K2 (grid) pins it as linear in depth by a test |
| a block container | nothing today: no line is sized by an atomic inline's baseline (§5.3, "A reader to come") | — |

Two reads in the code are made whether or not style asks for them: `cell_baselines` for every cell, and
`item_baseline` for every grid item of span 1 that `start_input` rejects (read). The first K2 makes both
conditional on the table above. Otherwise the read of an unmarked probe's box would fail on ordinary pages.

**The sources of a layout that owes a baseline, and when one is final at measuring:**

| Container | Sources, in order | Final at measuring when |
|---|---|---|
| a flex row | the baseline-aligned items of the startmost line (marked already); else that line's items in order-modified document order | the item is not stretched (its alignment is not stretch, its cross size is stated, or a cross margin is auto); or its stretched size is known before: a single-line container with a definite cross size (Flexbox §9.4: "the cross size of the flex line is the flex container’s inner cross size"; §9.8 item 3) |
| a flex column | the startmost item | F1 is made at the item's final cross size (§5.1 (a)) and flexing leaves F1's main size: the container's main size is auto, with no minimum and no maximum, so there is no free space. Else not final; "the main size after flexing" is what changes. The code's placing call differs here from Flexbox §9.8 (§10.2, point 2) |
| a grid | the baseline-aligned items of the first non-empty row track (marked already); else that track's items in grid order; a spanning item counts if its span starts there | the item is not stretched on the block axis, and no block size, minimum or maximum of it depends on its area (a percentage resolves only against the area, Grid §12 step 4); or its area is known before: every row track it spans has a fixed size, and it spans one row, or the space that gaps and `align-content` add between its rows is known before measuring (the Note at Grid §12.1 step 5). Else the baseline call, which is G4 with the mark: one request serves both |
| a table | none. The baseline cells of the first row are marked already; without one the baseline is the lowest content edge of that row's cells (Tables §3.10.2), which is no child's baseline | always. The code takes that edge in the second cell loop, from what the placing calls returned (read); K2 (tables) takes it from T3's boxes (§5.6) |
| a block container | its in-flow children in order; in a line the text, or the first atomic inline where no rendered text precedes it (the packer reads only that one; read) | always: a child has one request. A multicol returns no baseline (read) |

**The cost** is E8 of §5.3: a child has at most two requests per layout of its container, and the count is linear
unless a sender of the first table sits above a container with a source that is not final, and they alternate.
**Which pages reach E8**: `align-items: baseline` or `align-self: baseline`; a cell that is not `top`, `middle` or
`bottom`, which an author gets by `vertical-align` on the cell, on its row or its row group (cells inherit it), by
`valign="baseline"`, by a reset sheet, or by `display: table-cell` on an element the HTML rules do not match. An
ordinary HTML table does not: HTML §15.3.8 makes its cells `middle` (§3).

**Rejected.** By PM 2786: choosing "not final" by "did stretch change the size" (the first probe then needs the
mark, and default rows with a taller sibling per level are 2^k); one probe at "auto, but at least as large as the
other items"; a returned flag "my baseline does not depend on my block size" (B1 and B5 of the ruling rule out a
hand-written condition per formatter); a probe that answers with the baseline before stretch. With draft 5: an
unmarked probe that answers wherever its sources happen to be final. It costs the same, since only the baseline
call costs. But a sender that forgot the mark would then fail only on a fixture with a source that is not final;
as the rule stands it fails on every fixture.

Receiver of the fix: `#11-flex-grid-baseline-fallback-reads-stored-box`, widened (§9.2); the flex part before K2
(flex), the grid part before K2 (grid). The first K2 to land carries the field, the mark at every sender of both
tables (flex, grid and table layout, block and inline layout) and the two conditional reads. A formatter without
its K2 still places under a probe (E9) and answers from those boxes; their requests have the mark by point 2. Each
formatter's K2 brings only its own baseline call.

### §5.3 The exceptions to R2, with their counts

An exception at one level multiplies the probes that level sends, once; everything below adds as before. A level at
formatter depth j that sends c probes adds (c − 1)·(j + 1) content layouts to every box below it (model: 14 against
9 for a box at depth 8 below a two-probe level at depth 4). An exception at every level of a chain is exponential.
So each row says how often it can repeat. The exceptions raise measures too: the bound c·k(k+1)/2 of §1 holds
outside them, and §7 pins their measure counts with their layout counts.

| | Exception | Probes of one child per container layout | Can it chain? | Receiver |
|---|---|---|---|---|
| E1 | Flex with a block main axis, until PR 5's plan settles it (§5.1); after it, a column's item whose inline size depends on its block size (§5.1 (b)) | 2 (F1, F3); where both are fit-content requests, each also costs one content measure at the entry (§7, C4) | yes | PR 5; K2 (flex) does not cover columns before it. The items that keep two probes: `#11-kept-layout-result-shapes-above-constant` |
| E2 | Grid, G4 where the box kept from G3 cannot answer: the item has a percentage block size, minimum or maximum, or is subgridded, or has an auto block size with a stretched assignment, and `start_input` rejected it or it is baseline-aligned | 2 (G3, G4) | yes, by nesting such items | `#11-kept-layout-result-shapes-above-constant` |
| E3 | Grid with a subgridded item: sizing runs up to 3 passes, each with G3 (read, `max_passes`). CSS Grid 2 §12.1 steps 3 and 4, when built: an item whose min-content contribution changed with the column sizes of step 3 is measured again in step 4, "once only" | 3 (4 with G4) for subgrid; 2 for steps 3 and 4 | yes | the same slot; steps 3 and 4 are PR 4's to place |
| E4 | Multicol: a child of a column gets one request per column run it is in. A balanced fill makes 1 run for M1, at most 10 trial fills of at most columns + 1 runs each, and the last fill; content without height has M1's run and the last fill (#1193). With `column-fill: auto` and a definite height there is the last fill alone | 1 per column run, so R2 holds in the run's frame (§5.4). Per layout of a definitive multicol (derived): a child that stays in one column has at most 12 layouts, 11 of them probes, and at least 2; one that enters every column has up to 1 + 10·(columns + 1) probes; one that does not fit at a column's end is laid out there and again in the next run. Under a probe the runs of the last fill are probes too. Under `column-fill: auto` a child that crosses n columns has n layouts | yes: nested balanced multicol is up to 12^d (the multicol plan's measurement), and 2^d where the content has no height, which had 1 layout before #1193 (PM 2842: 2^40 at 40 levels); nested `column-fill: auto` is n^d, 2^d for a child over two columns | the same slot (§9.1) |
| E5 | A probe that was given a fragmentainer places, because the code finds the break from the placed items (read; §3). Its items get the measuring and the placing call, both probes. The items themselves get no fragmentainer (`fragmentainer: None` in F3, F4, T3, T4; read), so R1 holds again below them | 2 | yes, through any multicol that fragments its children, also without E4's search: flex > multicol with `column-fill: auto` > flex … gives p = 2p + 1, so 2^k layouts at k such levels (model: 256 at 8). Also reached below a paged scroll container (the plan review's reading, not read here) | the same slot |
| E6 | An orthogonal box: the probe O1 comes from a measure, not from a container's layout. It gets one content layout per measure that reaches it, so k(k+1)/2 for one such box at depth k. A chain that alternates writing modes doubles per level (4,096 at 12 levels, measured for `#11-orthogonal-atomic-chain-doubles-layout`) | not counted by R2; per frame, as many as the frame's measures of that box (c of §1) | yes | `#11-orthogonal-atomic-chain-doubles-layout`, with PR 4 (§9.2) |
| E7 | A scroll container: the entry lays it out twice, first with `measuring`. This is the entry's own layout, not a request from a formatter | not counted by R2 | adds, see below | none: stays; the quadratic chain is recorded in the same slot |
| E8 | The baseline call (§5.2, point 3): a sender that reads a child's baseline for its own size (a flex row with a baseline-aligned item, a table with a cell that is not `top`, `middle` or `bottom`) alternating with a container one of whose sources is not final at measuring (a default row, a grid with auto rows, a column whose main size is not auto) | 2 for such a source: the measuring call and the baseline call. The level above turns each of the two into a marked probe of its own item | yes: it doubles every pair of levels. Model, innermost box: a default row in a baseline row, the baseline row outermost, 10, 46, 766, 12,286 at depth 4, 8, 16, 24 (3·2^(d/2) − 2, about 1.41 per level; main 3 per level), and 7, 31, 511, 8,191 with the default row outermost; flex > grid > table with baseline cells 13, 121, 9,841 at depth 6, 12, 24 (about 1.44 per level; main about 3.6). Not alternating, it is linear: nested tables d + 1, nested baseline rows d + 1, d default rows inside one cell 2d + 2; where the sources are final at measuring (a single-line row with a definite cross size, a column with an auto main size) the alternating chain is d + 1 | the same slot (PM 2786) |
| E9 | Until a formatter has its K2, its placing call under a probe is itself a probe (it copies `is_probe`) | 2 (the measuring and the placing call) | yes: that formatter's 2^d of §4.2 | that formatter's K2; the last K2 to land deletes the kind |

**Grid's `row_measurement` (E2).** `row_contributions` keeps the box of G3 in `GridItem`'s `row_measurement`, and
`measure_in_area` uses it in place of G4 when the column span is the same, there is no subgrid, no block-axis size
depends on a percentage, and either the block size is stated or no block size is assigned (read). It is reuse inside
a formatter under a hand-written condition, the form B1 and B5 of the ruling rule out. It stays in this stage, named
as an existing exception: it is what lets grid meet R2 for most items that need G4. K2 (grid) does not widen it.
Receiver: `#11-kept-layout-result-shapes-above-constant`; K1 deletes it, and G4 becomes an ordinary request at the
entry (§8.1).

**The scroll container recurrence (E7; read, model).** The entry runs `dispatch_inner` twice for a scroll container
whose input is not `measuring`: once as a probe with `measuring` set, once as asked. Below a `measuring` layout no
scroll container branches again. Take a chain in which every level is a flex scroll container, and count the
layouts of the box at depth k by kind: D(k) definitive, P(k) probes without `measuring`, M(k) with it.

    D(k) = 1        P(k) = P(k−1) + D(k−1) = k        M(k) = M(k−1) + 2·D(k−1) + P(k−1),  M(0) = 1

So M(k) = 1 + k(k+3)/2 and the total is k²/2 + 5k/2 + 2: 14 at depth 3, 44 at depth 7, 152 at depth 15 (model).
It **adds and does not multiply**: each level adds a term linear in depth, so a chain of scroll containers is
quadratic. A single scroll container at depth j adds j + 1 to every box below it. Measures rise with it (model):
16 and 112 for the box at depth 3 and 7 of that chain, and 56 against 36 for the innermost of 8 levels with one
scroll container at depth 4.

**A reader to come (E8 at default styles; not built).** Today no line is sized by an atomic inline's baseline.
docs/plans/2026-11-inline-vertical-align.md changes that (its §1: "Give each owner its own strut and layout bounds,
and each atomic inline its margin box … Include each owner's aligned bounds once when calculating line extents,
baseline and next-line origin"). A block container then reads the baseline of every atomic inline for its own size,
at the initial `vertical-align: baseline`, and is a sender of §5.2's first table in every layout. An inline flex
container in a block in an inline flex container, and so on, then has 2^k content layouts of the innermost box at k
such levels (derived: 16 at 4, 256 at 8), at default styles. Receiver: that plan; its implementation PR states this
count, and either keeps the acceptance of §1 or names the shape in `#11-kept-layout-result-shapes-above-constant`
through the PM.

### §5.4 R2 and D as invariants, in frames

Count tests see only their fixtures. R2 and D are also asserted where they can be seen for every tree: at the entry.
The assertions exist in debug builds only.

- **A frame per content layout.** `dispatch_inner` opens a frame for its duration. Every request that arrives at
  `dispatch_layout_child` with `is_probe` set is counted in the innermost open frame, under its child: the
  measuring calls (F1, F3, G1 to G4, T1 to T3, A1, O1) and a child laid out as a probe because its parent is one (a
  block child of a probe; one request). A probe the entry makes itself (S1) is not a request and is not counted.
  The root's request arrives with no frame open and is not counted either.
- **A frame per column run.** A multicol fills; it has no measuring call. The two places that call
  `stack_block_children` for one column, the loop body of `fill_columns_sequential` and `probe_total_height`
  (crates/layout/elidex-layout-multicol/src/fill.rs, read), each open a frame around that call. The requests of a
  column's children are counted there and not in the multicol's own frame, so R2 holds as it stands: one probe per
  child per run. An atomic inline of a child that continues across columns is requested by that child's own layout,
  once per layout of it, and the child has one layout per run it is in. A float also gets one request per frame, but
  not always from its parent: a float in a run of adjoining margins (docs/plans/2026-12-margin-collapsing.md §6.2,
  §6.3) is requested by the layout that ran the look-ahead for that run, which is an ancestor of its parent or the
  column run itself, with that layout's `is_probe`; the request is counted in the innermost frame open at that moment,
  and the float's parent only places it and sends it no request. Neither needs a rule of its own.
  (The architect's ruling r1, PM 2855, word for word. The margin plan is not on main: branch
  `layout-margin-collapse-positions`, head 4e53f2a4d.)
  A request is recorded once, in the run's frame, which is nested in the multicol's. When it closes, the run's
  frame folds its set of children, and whether the run belongs to the last fill, into the multicol's frame.
- **`ProbeKind` (NEW)**, a closed enum carried by each request: the ordinary measuring call, and one variant per
  exception of §5.3 that a frame counts (E1; the width probes before PR 4 and PR 2; G4; the subgrid passes; the
  placing call of a fragmented probe; the orthogonal probe; the baseline call; the placing call of E9, which the
  R1-off arm of the tests S1 and E sends too). A multicol has no variant, since a run is a frame. The assertion is:
  at most one ordinary probe per child per frame, and at most the stated count for each named kind.
- **D in the same frames** (the architect's condition 2). When a frame of a definitive layout closes, every child
  that received a probe in it has also received a definitive request in it. For a multicol D is asserted on its own
  frame, over the sets its runs folded in: every child that was requested in any run has a definitive request in a run of the last
  fill (the one call of `fill_columns_sequential` that is not a search probe). That fill is the definitive one;
  M1's run and the runs of the trial fills never are. A child that continues across columns gets several
  definitive requests, which D allows.
- **An exemption from D hangs on an event, not on a kind.** The fill reports that it stopped at
  `MAX_OVERFLOW_COLUMNS`; only then, and only for the children it did not reach, D is not asserted. Exempting M1 as
  a kind would also silence the height-0 return and the repeated forced break of §5.5. The one exempt kind is the
  orthogonal probe (§5.5). This does not replace the search of §5.5: the assertion sees a child that was probed and
  not placed, not a child that got no request at all.
- So the list of variants is the list of exceptions. A unit that removes an exception deletes its variant, and a new
  repeat cannot be added without adding a variant with a count and a receiver.

The first K2 to land carries the frames, the enum, the mark's field with its senders (§5.2) and the two assertions
(§6); its plan chooses the form (a field of `LayoutInput` or a scoped call around the request, and whether the
frames exist in release builds). Not seen by the assertions: a formatter called directly by a test, which opens no
frame; a request that arrives with no frame open (from `finish_initial_positions`, and from the
`stack_block_children` of a root without a box; the plan review's reading); the number of column runs of a fill.

### §5.5 Definitive exits

D must hold before R1, because R1 turns "left at probe positions" into "children never placed". The three exits a
multicol had are closed by #1193 (read at e09df8cf9); D's assertion is their regression test.

| Exit | State (read) | Unit |
|---|---|---|
| `fill_columns_balanced` returned after M1 when the content's height was 0 or less | A probe writes no `InlineFlow` and no fragment, so a `height: 0` block holding text lost its lines and a positioned descendant had no box. The last fill now always runs, in columns 0 high. Cost: such a multicol lays its children out twice, so a nest of them is 2^d where it had 1 layout (PM 2842; E4) | landed, #1193; closes `#11-multicol-balanced-fill-ends-on-probe` |
| `stack_block_children` broke before a child with a forced `break-before` also when that child was the first of the resumed fragment | The token named the same child again, so a fill repeated to `MAX_OVERFLOW_COLUMNS` and that child and all after it got no definitive layout (1000 columns for two blocks). A defect against CSS Break 3 §4.3: the break occurs between two siblings, once | landed, #1193; closes `#11-forced-break-repeats-at-resumed-child` and `#11-column-break-before-second-child-ignored` (the same cause) |
| A block that overflowed its fragment made a break token for the next child also when nothing came after it | An empty column or page followed an overflowing last child, and a balanced search accepted a height its content went past. The search now asks two facts: the token says whether content is left, the stack result's overflow flag whether it fitted | landed, #1193 |
| Content past multicol's overflow-column cap, and entities no definitive layout reaches | they hold what the last probe wrote | exists on main; receiver `#11-layout-box-retained-after-display-none` (Owner Layout; L1 writes it), which removes at the end of `layout_tree` the box of every entity no definitive placement marked. Not a prerequisite: R1 changes which stale box such an entity holds, not whether it holds one |
| `layout_table` returns before its second caption loop for a table without cells | a bottom caption is not laid out at all | outside this plan: slot `#11-table-bottom-caption-dropped-without-cells` (PM 2764); R1 does not change it |
| `MAX_LAYOUT_DEPTH` | children past the limit are not laid out, probe or not | a limit; unchanged |

**What is exempt from D's assertion** (read):

| Kind | Why the probed child gets no definitive request in the same frame | Needed |
|---|---|---|
| the orthogonal probe (O1) | it is sent by a measure, which recurses: the box can be a deeper descendant of the frame's entity, and its definitive layout arrives in its own parent's frame | yes |
| not a kind but an event: the last fill stopped at the overflow-column cap | `fill_columns_sequential` stops at `MAX_OVERFLOW_COLUMNS` (1000) in the last fill too, while M1 has probed every child | yes, for the children the fill did not reach (§5.4); its receiver is the retained-box slot of the table above |
| a balanced multicol whose content has height 0; a forced break repeated at a resumed child | the return after M1; the fill that never got past the child | no: both are fixed (#1193) |
| a table without cells and its bottom caption | the caption gets no request at all, probe or definitive, so the assertion does not see it | no kind; slot `#11-table-bottom-caption-dropped-without-cells` |
| the depth limit | a probe and a definitive request to the same child carry the same depth, so both run or neither does | no kind |

Looked for and not found (read): an early return between the measuring and the placing calls in `layout_flex`,
`layout_grid`, `layout_table` and `layout_absolutely_positioned`; the entry always follows S1 by the layout asked
for. Each K2 plan repeats this search for its formatter at its base.

### §5.6 What a formatter's K2 plan must show

1. **E by a test.** For every fixture of the formatter's suites and for the edge cases below, the box a probe returns
   under R1 (size, baseline, margins) and its two propagated break values equal those of the same probe with its
   placing calls made, by a `#[cfg(test)]` switch. Edge cases: baseline alignment, a stated cross size, stretch,
   `wrap-reverse`, auto margins, a relatively positioned item, percentage block sizes, an item that is itself a
   scroll container; and for the baseline, with the mark set and unset: a source that is final at measuring and one
   that is not, for each reason §5.2 gives; the example given there; a column; a first source without a baseline of
   its own, followed by one that has one, and by none.
2. **Every read after the placing calls is accounted for.** The plan lists what its formatter computes after placing
   and returns or uses: stored-box reads (in production code of the flex crate the two of §5.2, in the grid crate the
   fallback baseline, in the table crate none, in multicol's fill two; read, by a search for `LayoutBox` reads in
   each crate), `collect_abspos_static_positions`, fragmentation, `fill_rows`, the lowest content edge of a table's
   first row. Each is moved before placing,
   computed from returned boxes, shown unused under a probe, or is the reason a probe places (E5). A probe that did
   not place returns no static positions.
3. **S by a test** (§7, S1), and the search of §5.5.
4. **Its R2 exceptions**, each with its count and its `ProbeKind` (NEW), and its count tests (§7).
5. **The comparison is not between the measuring and the placing call.** Those two differ by design (the assigned
   cross size, definiteness per Flexbox §9.8, margins): a column inside a stretched row flexes its items against an
   auto height when measured and a definite one when placed. E compares one probe with and without its placing
   calls, with the same input.

## §6. Units, order and counts

| Unit | Deliverable | Waits for | Innermost box after it (chain, d deep) |
|---|---|---|---|
| PR 5 (intrinsic plan) | flex items measured, not probed: F1 (inline main axis) and F2 go; the column settlement of §5.1 | as that plan says | flex 2^d |
| **Flex baseline fix** | §5.2 for flex: no stored-box read, positions computed apart from placing | nothing; before K2 (flex) | unchanged |
| Multicol exits PR | §5.5: the forced break at a resumed child, the empty column after an overflowing last child, the return at height 0 | landed, #1193 | unchanged, but a nest of balanced multicols without height: 2^d where main had 1 (PM 2842) |
| The unit of `#11-bfc-root-beside-float-overlaps` (PM 2790) | a box that establishes a formatting context is placed beside the floats of its block formatting context (CSS 2 §9.5); a short plan of its own comes first | the stack unit (landed, #1178); before the first K2 | its plan states how many requests it sends a child: one, or a `ProbeKind` with its count |
| **K2 (flex)** | R1 for flex, with its baseline call; count tests. As the first K2 to land (expected) it also carries the frames, `ProbeKind` (NEW), the two assertions of §5.4 (R2 and D), the counters of §7 for all entities, and the mark for every formatter: the field, the mark at every sender of §5.2 (in flex, grid and table layout, and in block and inline layout) and the two conditional reads. If another K2 lands first, that one carries them | PR 5, the flex baseline fix | flex d + 1; measures d(d+1)/2 |
| Writer-removal PR | grid's two style writers go, after a check that they change no value: `blockify_item_styles` and `save_descendant_styles` / `restore_descendant_styles` (§9.4) | nothing | unchanged |
| PR 4 (intrinsic plan) | grid items measured: G1 and G2 go | as that plan says; the writer-removal PR | grid 2^d |
| **Grid baseline fix** | §5.2 for grid | nothing; before K2 (grid) | unchanged |
| **K2 (grid)** | R1 for grid, with its baseline call (G4 with the mark); E2 and E3 as named kinds; count tests, one of them for nested grids with baseline-aligned items (linear today, §5.2) | PR 4, the grid baseline fix | grid d + 1; a mix of flex and grid d + 1 once both have their K2 |
| PR 2 (intrinsic plan) | T1 and T2 go | as that plan says | tables 2^d |
| **K2 (tables)** | R1 for tables; the first row's content edge taken from T3's boxes (§5.2); count tests | PR 2 | tables d + 1 |
| The last K2 to land, whichever it is | the mixed tests of §7 (C2) and the deletion of the kind of E9 | all three K2 | any mix of the three at default styles d + 1 |
| **The counter for real sites** | §8.2: the counts of layouts (from K2 (flex) on also per `ProbeKind`, so that condition 3 shows as a number), measures and boxes of one pass outside tests, behind a feature that is not compiled by default, written out through the diagnostic output that already exists (PM 2776) | nothing (PM 2794); before G3's first record | unchanged |
| **The measurement** | §8.2 | the counter; K2 (tables), or 2027-02-28 if that comes first | — |
| K0, K1 (the kept result) | §8 | not built; opened by the PM on §8.2 | target: a constant |

Every unit's owner is Layout. Each unit marked bold has its own plan and `/elidex-plan-review`.

Not prerequisites of any K2 (PM 2768; the architect's note): the stack unit (landed, #1178) and the writer-removal
PR. Both served the kept result (sizes independent of position; layout writes no render input). The
writer-removal PR stays a prerequisite of PR 4, for grid's two style writers only (PM 2762, PM 2768). BX-2b and
BX-4 are not prerequisites of this stage either (§9.4).

Files and branches the units meet (each unit's plan checks them at its base):

- **Files over 1000 lines** (the touch-time split rule): `.claude/tools/render_constructs_ratchet.py` (1,111) and
  its test file, which the writer-removal PR extends (§9.4); the unit's plan judges whether there is a real seam
  and, if so, splits in a commit of its own first.
- **Open branches in the same code**: `l1-calc-nested-comparisons` and `bx1-document-root` (named by the plan
  review of draft 3; not read here), and `layout-margin-collapse-positions` (the margin plan; §5.4).
- **PM 2767's tests** (a table one of whose parts is a slot, which layout's own fixup writes) are K2 (tables)'s:
  the cases S1 and E of §7 run on that fixture too.

Until a formatter's K2 lands, a nest that contains it keeps that formatter's factor per level (the second row of
§4.2's table, or the first before its intrinsic PR; E9). The bound d + 1 is for nests all of whose formatters have their
K2.

## §7. Tests

The counters live in elidex-layout beside `TRACK_TOTAL`, and in elidex-layout-block beside `MEASURES`. Both count
one tracked entity today (read); K2 (flex) makes them count every entity: content layouts (runs of `dispatch_inner`,
probe and definitive apart) and measures (calls of a measure entry).

**Every formatter's K2 carries these**, for its formatter, with one item per level and again with a second child per
level (a block with one line):

| Case | Tree | Expected (model), for the box at formatter depth k |
|---|---|---|
| C1 | the formatter nested 4, 8 and 16 deep, auto sizes, default alignment | exactly k probes and 1 definitive layout, for every box; innermost 5, 9, 17. Measures exactly c·k(k+1)/2 with the unit's stated c: 10, 36, 136 for c = 1 |
| C2 | mixed nesting: the formatter alternating with block, 16 deep. With the last K2: flex in grid in table, 18 deep, twice: (a) cells as the specifications' defaults make them (`middle`); (b) cells with `vertical-align: baseline` | block levels add nothing: 9 for flex and block. (a) 19, linear. (b) the measured count, pinned as a shape of E8 (model: 13, 121, 1,093 at depth 6, 12, 18) |
| C3 | stretch at every level (a taller sibling per level); percentage block sizes at every level, under a root with a stated height so that they resolve | stretch: the same counts, since without kept results it does not change how many layouts run. Percentages: the same counts for grid and tables. For flex an item with a percentage that resolves gets no measuring probe (a row skips F3 for a stated cross size; in a column the basis resolves, and F3 is gone after PR 5): 0 probes and 1 definitive layout for every box, and k measures (derived) |
| C4 | each exception of §5.3 the formatter has, once at depth 4 of an 8-deep chain, and at every level of a 4-deep chain | its stated count, layouts and measures (model, c = 1): one two-probe level at depth 4 gives the innermost of 8 14 layouts and 51 measures; a three-probe level there 19 layouts; two probes at every level 2^(k+1) − 2 probes (31 layouts, 26 measures at depth 4), three at every level 121 layouts. E1 where both requests are fit-content requests: 14 and 56, and 31 and 52 (derived). E8: 10 and 46 at depth 4 and 8, the baseline row outermost. E5: 2^k at k levels of grid in a `column-fill: auto` multicol (a multicol with a stated height in a flex row gets no measuring probe). E4: the measured count, with the bound of §5.3. Pinned as measured shapes, each with its receiver |
| C5 | a scroll container at depth 4 of an 8-deep chain; every level a scroll container, 8 deep | 14 layouts and 56 measures for the innermost; for the box at depth k of the second chain k²/2 + 5k/2 + 2 layouts (44 at depth 7) and the model's measures (112 at depth 7) |
| S1 | state: every fixture of C1 to C5 and the formatter's existing suite, on two fresh DOMs, R1 on and off. With R1 off the innermost box has 2^d layouts (65,536 at depth 16), so that arm runs the chains at depth 8 or less | every component of every entity a definitive layout placed is equal: children, `ComputedStyle`, `LayoutBox`, `InlineFlow`, `InlineClientRects`, `MulticolInfo`, the fragment store |
| E | §5.6, point 1; and one page: the shallow page of §8.2 with `align-items: baseline` on its header and its cards' footers and a table with baseline cells in a card | equal, for every probe the page's layout sends |
| A | a `#[cfg(test)]` formatter that sends two ordinary probes to one child; the same in two column runs of a multicol | the R2 assertion of §5.4 fires; across two runs it does not |
| DA | a `#[cfg(test)]` formatter that, in a definitive layout, probes a child and returns without a definitive request to it; the same with the probe marked as an exempt kind | the D assertion of §5.4 fires; with the exempt kind it does not. A multicol whose last fill reports the cap: no assertion for the children it did not reach, an assertion for one it reached and did not place |

Flex's C1 runs for rows and for columns. Before any K2, the same counters record main's numbers for the fixture
(3^d, 4^d), so each PR shows its own fall. The R1-off arm of S1 and E sends its placing calls with the kind of E9,
so that the assertion of §5.4 stays on in both arms.

Every existing layout test is a regression test and must not move: a definitive layout is unchanged.

## §8. The kept result (K0, K1): design and when it opens

Not built in this stage (PM 2768). This section keeps draft 2's design in the form the review corrected, so that
whoever opens it starts from the corrected form. Draft 2 (662f785d2, §5.2 to §5.9) has the long form.

### §8.1 The design, as corrected

**What it is.** A probe's result is kept on the entity, with a record of the inputs its layout read. A later probe
of the same entity that agrees on every input that was read is answered without a content layout. A definitive
layout always runs. With R1 and R2 in place, each box then has 2 content layouts per pass (one probe, one
definitive) and a box at depth k is measured about 2k times (model: 2k − 1): B7's constant for layouts.

- **The record (B1).** `InputReads` (NEW): one flag per input a layout reads only sometimes (the block-axis
  percentage basis, the available block size, the assigned block size, the viewport, the scroll edges, the parent's
  floats, the fragmentainer and break token, subgrid tracks). It is returned in `LayoutOutcome`.
- **The kept value and the one entry (B3, B5).** `KeptLayouts` (NEW), a component on the entity, private to
  elidex-layout: the compared inputs, the record, the returned box relative to the request's offset, the two break
  values. `dispatch_layout_child` decides hits and stores; no formatter keeps anything. Grid's `row_measurement`
  is deleted by K1.
- **Lifetime (B2).** One pass, ended by a guard, `LayoutPass` (NEW), whose drop removes every kept value. Within a
  pass the render inputs do not change because layout writes none (§9.4).
- **Unkeepable inputs (B6).** A layout that read a present fragmentainer or break token, the parent's floats,
  subgrid tracks or a scroll edge's position is not kept.

**Requirements from the review** (each is a condition on K0's or K1's plan):

| From | Requirement |
|---|---|
| F1 | No formatter reads a stored box it did not lay out in the same call. The baseline fix (§5.2) removes the known ones; K1's plan repeats the search (draft 2's obligation K1-a, with the bodies it lists as not read to the end) |
| F2 | The last layout of every placed entity in a pass is definitive (§5.5). K1's plan shows it for every site of §4.1 |
| F3 | Absence is a value. Reading an input that is `None` is a read of "absent", recorded and compared like any other; "unkeepable" applies only to a present value. The plan states this per flag, with a test for a layout that asked for a fragmentainer and got none |
| F4 | A record names reads of the request the layout was given, never of an input the formatter built for its own children. A child's reads of a value its parent created (a column's fragmentainer, a block's float context) go to the child's record and stop at the creator. The plan gives the rule for each lifted flag |
| F5 | The recorded fields are private to a leaf module that holds `LayoutInput` and its accessors. Today the type is in the crate root of elidex-layout-block, so every module of that crate (block, inline, positioned, intrinsic) can read a private field. K0 moves the type first |
| F6 | `LayoutEnv` gives no second path: it holds the same recorded fields behind the same accessors, instead of public copies of `viewport` and `scroll_limits` |
| F7 | A full `KeptLayouts` never costs more than no mechanism: when its bound is reached it keeps what it has and stores nothing new, instead of evicting. The bound is derived from the questions one entity is asked after K2 (its measuring probe, S1, O1 or A1), and the count tests assert that no fixture reaches it. K1 lands only after the K2 of every formatter, so the intermediate state that was exponential in the stretch shape (232 layouts at depth 20 in the review's model) does not exist |
| F10 | The percentage fixture has a stated block size at its root, so that the percentages resolve and the block basis is really read |
| F11 | The assigned main size and its definiteness are always-compared inputs: a column in a stretched row gives its items different main sizes when measured and when placed (Flexbox §9.8) |
| F16 | K1 follows K0 with no other unit between, and K0 carries the record half of the tests, so the record has a reader from the start. `KeptLayouts` gets its BX-0 census row in K1, as B5 says; draft 2's "only if a reader outside layout appears" is withdrawn |
| PM 2767, the ruling's correction 2 | A pass in which the fixup walk left out any table keeps nothing: one source for the mark (the walk's own `walk_leaves_out`), removed with BX-4. Ordinary tables are kept before BX-2b only if the unit's plan shows that the assertion BF-2 put in `fixup` covers every write in table layout, tree and style; otherwise BX-2b first |
| M1 | The entry copies and compares recorded inputs without reading them. Those operations live beside the type, in elidex-layout-block, and hand out no value: elidex-layout asks "do these two requests agree on the inputs this record names" and never sees a field |
| M2 | A relative offset in percent reads the percentage basis (`basis.size`), so it sets the block-basis flag and not the available-block-size flag, where draft 2's table put it |
| M3 | The scroll container's measuring layout is a call of `dispatch_inner` from inside the entry, so it passes no entry step. The plan says for it, as for any request: whether it is answered from a kept result, whether its result is kept, and how its record reaches the caller's |
| M4 | The plan lists every entry that opens a pass. `layout_page_entry` is called from inside elidex-layout and also from elidex-render (crates/core/elidex-render/src/builder/paged.rs), so the guard is opened by the entry function itself, not by one of its callers |
| M15 | A layout that met only percentages against an indefinite block size has read "absent" (F3). CSS Sizing 3 §5.2.1 (Intrinsic Contributions of Percentage-Sized Boxes) covers the contribution only: a cyclic percentage in a preferred or maximum size is treated as the property's initial value there (for a replaced box's min-content contribution, resolved against zero). The rule for layout itself is the size property's own, and K0's plan looks its section up. The shapes where the basis is really read at every level have their receiver in `#11-kept-layout-result-shapes-above-constant` |
| MIN (the architect's list) | The basis for the bound and for comparing f32 by bits; the nesting of two guards when the paged entry runs inside `layout_tree`; that a hit costs O(1) at the entry |

**One keeping mechanism, two kinds of answer (the architect's condition 3).** A kept contribution and a kept layout
result are not two mechanisms. Whichever is built first brings, and the other reuses: the pass lifetime and its
guard; the reliance on layout writing no render input, with what enforces it (§9.4); the rule that a pass in which
the walk left out a table keeps nothing, which applies to contributions directly, since the table measure
(`compute_table_intrinsic`) reads the tree without going through fixup; and one BX-0 census row. B1 applies to a
contribution's key in a small form: D5 of the intrinsic plan lists what tells two questions apart (axis,
constraint, percentage reference, subgrid tracks, depth left, the "no probe" mark). The plan that opens either
takes the ruling's B1 to B6 and its correction 2 as its base, and goes back to the architect through the PM where
structure is decided.

**What K0/K1 would not fix.** Measures stay linear in depth per box, not constant. If measuring is what the
measurement shows to be slow, the direct fix is keeping the two contributions of a box (D5 of the intrinsic plan,
PM 2762): a kept value with the same lifetime and component rules and almost no read record. In that case it is
built first (PM 2775).

### §8.2 When it opens: quantities, thresholds, date

**When.** At the landing of K2 (tables), or on 2027-02-28, whichever is earlier (PM 2768, as amended). If K2
(tables) has not landed by then, the measurement uses the formatters whose K2 has landed, and the PM also decides
whether the rest go first.

**Who counts on a real site** (the architect's condition 1; PM 2776). The counters of §7 are `#[cfg(test)]`. A small
unit of its own (§6; Owner Layout) builds the same three counts outside tests. The unit waits for
nothing and lands before G3 records its first site (PM 2794, which replaces "after K2 (tables)" of PM 2776): it
counts requests at the entry and calls of the measure, which exist today. A site recorded before the counter
existed is opened again by Layout with the feature on. So condition 1 has data on every date below.

- It is behind a cargo feature that no default build enables, so a build without the feature has no counter and
  no cost.
- Its output goes out through the diagnostic output that already exists: what the engine prints in a run, which a
  G3 record already copies (docs/plans/2026-12-m4-12-exit-gates-umbrella.md §7.2, "what the engine printed in that
  run"). It builds no second way to report beside H-1 and `#11-embedder-diagnostic-channel` (the same §7.2: "no
  second way to report load state or exceptions is built beside H-1's"; H-1 is that plan's headless load entry,
  §9). The unit's plan names the exact path at its base.
- In the G3 record the counts are an optional field. §7.2 there requires only what the shell prints today and the
  commit, so the walk-through does not wait for the counter; G3-2, which settles the record's shape, is asked only
  that an optional field can be added.

**If no G3 site has been opened by the measuring date** (PM 2776): the PM judges on conditions 2 and 3 alone.
Condition 1 is not counted as passed. It is judged on the day the records of G3-2's first five sites are complete;
until then `#11-kept-layout-result-shapes-above-constant` stays open, with its Re-eval-date on that day or
2027-04-30, whichever is earlier.

**How the quantities are counted**, in one layout pass (one `layout_tree`):

- **Layouts**: runs of `dispatch_inner`, probes and definitive layouts alike, including the entry's measuring layout
  of a scroll container.
- **Measures**: calls of a measure entry for a box (`compute_intrinsic_sizes`, `content_sizes`,
  `intrinsic_contribution`, the three the counter `MEASURES` already names), recursive calls included. A call that
  returns both sizes counts once. Measuring a run of text is inside its box's measure and is not counted apart.
- **Number of boxes**: distinct entities with at least one definitive run of `dispatch_inner` in the pass. Text
  nodes, table rows and row groups are never dispatched and are not boxes for this count.

**What the model gives** (handoff/layout/reuse-count-model.py; "kept" is the idealised K0/K1 of §8.1):

| Tree | (layouts + measures) ÷ boxes after K2 | the same with kept results | measure visits ÷ layouts after K2 |
|---|---|---|---|
| block only, 100 boxes | 1.0 | 1.0 | 0 |
| a shallow page: a header flex (a block and a nav flex of 6 links), a grid of 12 cards (each a flex of 3 blocks and a footer flex of two buttons, a button being a shrink-to-fit box with one block), an article of 30 blocks, a footer grid of 4 columns with 5 links each; 175 boxes, formatter depth at most 3 | 6.5 | 4.9 | 1.5 |
| 40 leaves under 1, 2, 3, 4, 6 nested flex containers | 2.9, 5.7, 9.3, 13.8, 25.0 | 2.9, 4.8, 6.6, 8.4, 11.9 | 0.5, 1.0, 1.5, 1.9, 2.9 |
| a mixed chain 8, 16, 24 deep | 18.3, 57.0, 117.0 | 9.0, 17.0, 25.0 | 2.7, 5.3, 8.0 |

**The thresholds** (adopted by PM 2775). Open K0/K1 when any one holds. The PM's starting values are kept where
the model supports them and replaced, with the reason, where it does not.

1. **On a G3 site, (layouts + measures) ÷ boxes is above 10**, for any of the first five sites recorded. The PM's
   starting value was 4. The model gives 6.5 for an ordinary shallow page and 5.7 for content under two nested flex
   containers, and kept results would bring those only to 4.9 and 4.8: a threshold of 4 opens K0/K1 on a healthy
   page that K0/K1 would not bring under 4. Above 10 means content sits under more than three formatters on
   average (9.3 at three levels, 13.8 at four), which is where kept results begin to save more than a third. The
   maximum per box of layouts and of measures is recorded with it. The value 10 rests on c = 1; a unit whose
   container makes more measures per item says so, and the PM reads the threshold against the stated c.
2. **The mixed nest 8 deep of the count tests (one item per level) takes more than 16.7 ms for one layout pass** in the setup of
   the measurement memo (release build, elidex-layout only; main: 1,082 ms for flex rows of that depth with one
   child, 0.3 ms for blocks). The PM's starting value was: 24 deep, measuring above 30% of the pass's time. The
   model says that condition is decided before anything is run: at depth 24 there are 8 measure visits per content
   layout, so measuring is above 30% whenever a measure visit costs more than 1/19 of a content layout (above 50%
   from 1/8). And the share cannot tell before from after: kept results lower layouts more than measures, so the
   share of measuring rises (8.0 visits per layout become 11.8). An absolute time at a depth where real pages can
   be is a test whose outcome is not known in advance: from main's 0.11 ms per content layout (derived from the
   measured 14.6 ms and 1,082 ms) depth 8 is about 5 ms of layouts plus 120 measure visits, under one frame if a
   visit costs a third of a layout and over it if a visit costs as much. Depth 16 and 24 are measured and recorded
   (counts and time, and the share of measuring); they do not open K0/K1 by themselves, because their counts are
   known now (57 and 117 visits per box) and no page of that depth is known. A real page of that kind is the third
   condition. The time is judged on the median of the runs; the machine and its load are recorded with it; when
   the machine is busy, instruction counts are given too (PM 2775).
3. **One of the remaining exponential shapes of `#11-kept-layout-result-shapes-above-constant` is found on a real
   site** (the PM's value, unchanged). The baseline shape E8 is one of them: baseline rows or baseline cells
   alternating with default rows, grids with auto rows or columns with a stated main size, three or more pairs
   deep (PM 2786).

If none holds, the slot stays open with the measurement appended and a new Re-eval-date, and B7 stays a target.

## §9. Other plans and slots

### §9.1 The multicol plan

docs/plans/2026-12-multicol-balance-memo.md (on main since #1164) stays on hold (PM 2768). Nested balanced multicol
is exception E4: up to 12^d on main, untouched by this stage. Its receiver is
`#11-kept-layout-result-shapes-above-constant`, and through it K0/K1 of this umbrella. If it has to be fixed before
K0/K1 open, what gets built is K0/K1; that plan's remembered search outcome is not revived as a mechanism of its
own (the architect's condition (d); to do otherwise goes through the PM to the architect). Two lines of that memo
name `compute_content_extent`: the `git grep` line of its verification, and §10.1, PM 2737 O7. L3's BX-1 (at
7fe3679a4, not landed) renames it `content_extent` and makes it walk the Document's flat tree once. The two lines
are corrected after BX-1 lands, not on this branch; O7's decision (a cursor relative to its own start) stands.

### §9.2 Slots

| Slot | Closed by | Proposed Re-eval-date |
|---|---|---|
| `#11-nested-flex-grid-items-laid-out-twice` (now 2026-12-31) | the flex half by K2 (flex), the grid half by K2 (grid); closed at K2 (grid). To append: measured 3^d and 4^d; the bound after K2 is depth + 1 layouts and k(k+1)/2 measures | 2027-01-31 |
| `#11-nested-table-cells-laid-out-twice` (now 2026-12-31) | K2 (tables). To append: measured 4^d; the same bound | 2027-02-28 |
| `#11-flex-grid-baseline-fallback-reads-stored-box` | widened (text below); the flex part before K2 (flex), the grid part before K2 (grid) | 2027-01-31 |
| `#11-multicol-nested-balance-exponential` | not by this stage. It stays open as the record of the shape and names `#11-kept-layout-result-shapes-above-constant` as its receiver | 2027-02-28, the measurement |
| `#11-multicol-nested-balance-residual-cost` | on hold with the multicol plan | 2027-02-28 |
| `#11-multicol-fragmentation` | unchanged. The sentence appended for draft 2 named a unit K5 and a test C8 that no longer exist; replace it by: "When K0/K1 of the layout umbrella are built, a nested multicol is kept only while `layout_multicol` reads no fragmentainer; the plan that fixes this slot says what that does to the count" | as it is |
| `#11-orthogonal-atomic-chain-doubles-layout` | PR 4 (intrinsic plan §8), whose plan shows a design in which a probe never measures a box measured before it. If that design is a block-extent question with no fit inside, PR 4 closes the slot. If it is a kept value, that is K0/K1, and the shape moves to `#11-kept-layout-result-shapes-above-constant` as condition 3 of §8.2 | 2027-01-31, with PR 4's plan |
| `#11-kept-layout-result-shapes-above-constant` | widened (text below); K0/K1 | 2027-02-28 |
| `#11-min-size-initial-value-auto` | unchanged (L1, after PR 5) | as it is |
| `#11-table-bottom-caption-dropped-without-cells` (PM 2764) | not by this umbrella; named in §5.5 as an exit that R1 does not change | as it is |
| `#11-multicol-balanced-fill-ends-on-probe`, `#11-forced-break-repeats-at-resumed-child`, `#11-column-break-before-second-child-ignored` | closed by #1193 (§5.5) | — |
| `#11-table-first-pass-percentage-height-basis` (new, PM 2775; §9.3) | its own fix; triggered by PR 2 or K2 (tables) | 2027-02-28 |
| `#11-ua-sheet-tables-incomplete` (Owner L1) | the two rules for cells landed with #1181 (§3); nothing of this umbrella waits for it | as it is |
| `#11-grid-track-sizing-ignores-baseline-shims` (PM 2794) | its own fix, not K2 (grid)'s; once built, a grid with a baseline-aligned item in an intrinsically sized track is a reader of E8 (§5.2) | 2027-02-28 |
| `#11-flex-collapsed-item-strut-second-round` (PM 2794) | its own fix; a second round repeats the measuring calls and gets a `ProbeKind` with its count (§3) | 2027-02-28 |
| `#11-bfc-root-beside-float-overlaps` (PM 2790) | its own unit, before the first K2 (§6) | 2027-01-31 |

**Widened text, `#11-kept-layout-result-shapes-above-constant`** — open, Owner Layout, Re-eval-date 2027-02-28.

> After "a probe does not place" (docs/plans/2026-12-layout-reuse-within-pass.md, units K2) a box at formatter depth
> k has k + 1 content layouts and k(k+1)/2 measures per pass. This slot holds what is above a constant per box:
> (1) that linear and quadratic part itself, and the chain of scroll containers, which is quadratic in layouts;
> (2) the shapes that stay exponential: (a) nested multicol: a column's child is laid out once per column run it
> is in, up to 12 times per balanced fill (12^d) and twice where the content has no height (2^d), and once per column it crosses under `column-fill: auto`; (b) a chain that alternates writing modes, one probe per measure
> of an orthogonal box, with `#11-orthogonal-atomic-chain-doubles-layout` until PR 4 decides; (c) grids with a
> subgridded item, up to 3 sizing passes, and CSS Grid 2 §12.1 steps 3 and 4 when built; (d) nested grid items for
> which `measure_in_area` cannot use the box kept in `row_measurement`; (e) a flex, grid or table box laid out as a
> probe with a fragmentainer, which places, through any multicol that fragments its children (2^k); (f) a container
> whose size depends on a child's baseline (a flex row with a baseline-aligned item, a table with a cell that is
> not `top`, `middle` or `bottom`) alternating with a container whose own baseline comes from an item that is not
> at its final size when measured (a default row, a grid with auto rows, a column whose main size is not auto),
> which doubles every two levels; (g) a column flex item whose inline size depends on its block size; (3) grid's `row_measurement`, an existing reuse inside one formatter
> under a hand-written condition. Receiver: units K0 and K1 of that umbrella (§8), a layout result kept on the
> entity with the inputs it read, with B7 of the architect's ruling (a constant number of content layouts per box)
> as their target. If one of these has to be fixed earlier, that mechanism is what gets built; no formatter gets a
> memory of its own. Trigger: the measurement of §8.2 at the landing of K2 (tables) or on 2027-02-28, whichever is
> earlier; or one of the shapes of (2) found on a real site.

**Widened text, `#11-flex-grid-baseline-fallback-reads-stored-box`** — add to the existing text:

> Also: `read_item_baselines` (elidex-layout-flex baseline.rs) reads the stored box of every baseline-aligned item,
> and an item with a stated cross size was not laid out by this call, so the box is the leftover of an earlier
> layout. Direction: baselines come only from boxes returned to this call; an item not yet laid out whose baseline
> is needed gets one layout for it, and the container's baseline is that baseline plus the item's computed offset
> on the block axis (the cross position in a row, the main position in a column), not a difference of absolute
> positions. The differences from CSS Flexbox 1 §8.5 and CSS Grid 2 §11.6 (the first item that has a baseline set,
> synthesis, `order`, the first non-empty track, last baselines) are closed or named by the fix's plan. The flex
> part lands before K2 (flex) of the layout umbrella, the grid part before K2 (grid): under "a probe does not
> place" there is no placed box to read.

### §9.3 Slot text: the first pass of table rows

**Proposed text, `#11-table-first-pass-percentage-height-basis`** — open, Owner Layout, Re-eval-date 2027-02-28.

> CSS Tables 3 §3.10.2 (Row layout, first pass): "cell heights are considered auto", and descendants of a cell whose
> height depends on a percentage of the cell's height "are considered to have an auto height if they have overflow
> set to visible, clip, or hidden or if they are replaced elements, and a 0px height if they have not". In
> `layout_table` (elidex-layout-table lib.rs) the first cell loop gives the cell the table's stated height as its
> block-axis percentage basis and containing-block height, so a cell with a percentage height is definite in the
> first pass and its percentage children resolve against it; a table without a stated height gives them no basis,
> and the 0px case is not built (read at main 2b436600b, not run). A defect against the specification. Not read: whether
> the second loop meets the condition of §3.10.6 for resolving percentages against the cell's used height.
> Trigger: PR 2 of the intrinsic plan or K2 (tables) of the layout umbrella, whichever touches the first cell loop
> first; neither changes this behaviour. A length stated on the cell is no part of this defect: the cell is laid
> out at auto height, and the length enters the row's height at the end of §3.10.2 ("the largest height specified
> on cells that span this row only"). Only a percentage height waits for §3.10.3 (Row layout, second pass).

### §9.4 Layout's writers, and the BX-2 plan

Draft 2 said the fixup call in `dispatch_inner` writes nothing in production. That is false for one class (PM 2767;
the ruling's correction 2; read): a table one of whose parts (the table, a row group or a row) is a slot is left out
by the walk before layout (`walk_leaves_out`), with everything below it (`in_left_out_table`). Inside it the calls
within layout are the first and only fixup, and they write the tree. The debug assertion in `fixup` already allows
exactly that class.

- The call in `dispatch_inner` stays, and goes with BX-4, together with the exception. It is not narrowed and gets
  no mark (PM 2767).
- The writer-removal PR removes grid's two style writers only (§6). As decided for draft 2 (PM 2755, PM 2763), the
  same PR extends BX-0's ratchet (`.claude/tools/render_constructs_ratchet.py`) with one more kind: a production
  write of a `ComputedStyle` under crates/layout. Its allowlist gets the rows of table fixup only, and the unit
  that deletes those rows is BX-4, not BX-2b.
- BX-2b removes table layout's own fixup calls for tables the walk did not leave out; the call in `dispatch_inner`
  and the exception go with BX-4 (PM 2775).
- This stage does not depend on any of it: R1 and R2 keep nothing, so a layout that writes the tree is no hazard to
  them. The rule for kept results is in §8.1.
- docs/plans/2026-12-render-constructs-bx2-box-relation.md carried the same premise in §4.1, §4.2, §4.3, §7.6, its
  cell F5 and §9; they were corrected on this branch with draft 3. The program's umbrella
  (docs/plans/2026-12-render-constructs-out-of-dom-tree.md) is corrected with drafts 4 and 5: rows BX-2 and BX-4,
  their removal columns included, and the three sentences that repeated the old split. The call in layout
  dispatch, the left-out exception and the ratchet's rows for table fixup are BX-4's (to tell L1). Three code
  comments repeat the premise (elidex-layout-table's fixup.rs, elidex-layout's layout/fixup_walk.rs, and
  elidex-layout-grid's helpers.rs for the blockify write); each is corrected by the next PR that touches its file,
  the grid one by the writer-removal PR.

## §10. Decisions

### §10.1 Decided

| Decision | By |
|---|---|
| The centre is R1 and R2; acceptance is content layouts linear in depth (worded anew by PM 2786, below); B7 is the target of K0/K1 | PM 2768, PM 2744; the architect accepts it as a stage |
| Order: PR 5 → the flex baseline fix → K2 (flex); PR 4 → K2 (grid); PR 2 → K2 (tables). The writer-removal PR is a prerequisite of PR 4 only; the stack unit and the writer-removal PR are not prerequisites of K2 | PM 2768 |
| K0/K1 are not built now; their design is kept, corrected; the PM decides on a measurement after the three formatters | PM 2768 |
| The remaining shapes and the linear part have one receiver, `#11-kept-layout-result-shapes-above-constant`, naming K0/K1; the multicol memo is not revived as its own mechanism | PM 2768; the architect's condition (d) |
| Each formatter's PR carries count tests at depth 4, 8 and 16 and for mixed nesting, and names its exceptions with counts | PM 2768 |
| Grid's `row_measurement` is named as an existing exception with a receiver | the architect's condition (e), adopted by the PM |
| The fixup call in `dispatch_inner` stays until BX-4, with no narrowing mark. For K0/K1: a pass in which the walk left out a table keeps nothing; ordinary tables before BX-2b only on the showing of §8.1 | PM 2767; the ruling's correction 2 |
| Contributions are not kept now; `LayoutBox` positions relative to the parent are not in this umbrella; `min-width`'s initial value goes to `#11-min-size-initial-value-auto` | PM 2762, PM 2763 |
| The thresholds of §8.2: 10 for condition 1, and "8 deep takes more than 16.7 ms" for condition 2, judged on the median with the machine and its load recorded, and with instruction counts when the machine is busy (was O1) | PM 2775 |
| If the measurement shows measuring to be the cost, the kept contribution (D5 of the intrinsic plan) is built first, before the kept layout result (was O2) | PM 2775 |
| The two new slots, the widened texts and the Re-eval-dates of §9.2 and §9.3 are registered (was O3) | PM 2775 |
| The definitive-exit fix goes ahead as a small PR although the multicol plan is on hold; its `height: 0` red test first confirms the defect (was O4). Landed, #1193 | PM 2775 |
| BX-2b removes table layout's own fixup calls for tables the walk did not leave out; the call in `dispatch_inner` and the exception go with BX-4 (was O5) | PM 2775 |
| The architect's second structure review (PM records, handoff/architect/reviews/2026-12-layout-reuse-within-pass.md-4eee957b.md) is PASS with three conditions, all adopted: (1) the counter for real sites is a small unit of its own (after K2 (tables) in PM 2776; now waiting for nothing, PM 2794), behind a feature not compiled by default, with its output on the existing diagnostic output and as an optional field of the G3 record; with no G3 site open by the measuring date, conditions 2 and 3 decide and condition 1 moves to the day G3-2's first five records are complete, at the latest 2027-04-30 (§8.2); (2) D is asserted in the same frame as R2 (§5.4, §5.5); (3) one keeping mechanism with two kinds of answer (§8.1) | PM 2776 |
| The baseline mark stays as one bool in the request. The alternating chain is a named exception (E8) with receiver `#11-kept-layout-result-shapes-above-constant`, and the order of the units does not change. The acceptance is "linear in depth at the specifications' default styles; exceptions are named", replacing PM 2744's wording | PM 2786 |
| The grid shims and the second round for `visibility: collapse` items have slots (§9.2); the table crate's row baseline is fixed in L1's table unit, with `#11-table-cell-set-height-content-alignment`. The counter for real sites waits for nothing | PM 2794 |
| A float in a run of adjoining margins is requested by the layout that ran the look-ahead; the sentence of §5.4 is the architect's ruling r1 | PM 2855 |

### §10.2 Open

Raised with draft 5, each for the PM (the first also for the architect, who passed draft 4's form):

1. **The baseline rule of §5.2 is restated**, with the same bool, the same exception and the same counts. Two
   things are smaller than in draft 4: the second probe is the item's placing call made under the probe, and the
   three cases are one test. One thing is new: the order of point 4, which draft 4 did not have.
2. **A column item's main size is definite when placed, whatever the container** (read,
   `relayout_item_at_position`: `definite_for_percentages` on the main axis is always set for a column). Flexbox
   §9.8 items 1 and 2 give that only for a container with a definite main size or an item with a definite flex
   basis. No slot known to this memo. It decides whether a column with an auto main size is final at measuring.
3. **A table cell whose `vertical-align` is neither a keyword of the four nor `baseline`** is offset by the row's
   baseline and does not feed it (§3). To L1's table unit, if PM 2794's receiver covers it.
4. **The reader to come of §5.3**: docs/plans/2026-11-inline-vertical-align.md is named as its receiver; that plan
   does not say so yet.

## §11. What was checked, and what was not

Checked by reading, on 2026-12-23, at main 2b436600b unless a line says otherwise:

- The entry: `dispatch_layout_child` (the fit-content measure, the scroll container's two runs of `dispatch_inner`,
  the copy of the input for the measuring run), `formatting_context`, `FormattingDispatch`, and the fixup call in
  `dispatch_inner`.
- Flex: `collect_flex_items` and `compute_automatic_minimum` (F1, F2 and their inputs), `layout_items_cross` (the
  skip for a stated cross size, the fit-content request of a column), `relayout_item_at_position`,
  `read_item_baselines`, `compute_line_baselines`, and `layout_flex` from the container's cross size to its end.
- Grid: `measure_in_area` with the `row_measurement` condition, `start_input`, `position_items` with its two
  baseline readers and its fallback baseline. At 84a5a6b27, not read again: `measure_item_content`,
  `row_contributions`, the sizing loop of `layout_grid` (`max_passes` is still there).
- Tables: both cell loops of `layout_table`, the row baselines and the table's own baseline; the two rules for
  cells in the user-agent sheet. At 84a5a6b27, not read again: `compute_column_widths`, `fixup`'s assertion,
  `walk_leaves_out`, `fixup_table`.
- Block and inline: where `stack_block_children` and the line packer take a first baseline.
- Multicol, at e09df8cf9 (#1193): `fill_columns_sequential`, `fill_columns_balanced`, and the PR's commit
  messages for the three exits.
- Specifications, with `.claude/tools/webref`: every section number and title of §3 (`heading`), and the quoted
  prose (`body`); for draft 5 the bodies of Tables §3.10.2, Flexbox §8.5 and §9.8, Grid §11.6, §12.1 and §12.5,
  Position §4.1.
- The counts: by the model script (96 checks, among them the six measured numbers of main and the three of the
  alternating chain). The numbers new in draft 5 are marked "derived": they come from a second small script over
  the same call structure, which is not in the PM records.

Not checked:

- Nothing was run. The counts after each unit are the model's; the model has one measure per item per container
  layout, which PR 5, PR 4 and PR 2 have yet to make true.
- "Read" facts taken over from draft 2 and not read again: that every caller of positioned layout other than flex,
  grid and table is gated on `!is_probe`; the callers of fragmentation in grid and table beyond their call lines.
- The cost of a measure visit against a content layout. §8.2's time estimates rest on main's measured times and an
  assumed ratio; the measurement replaces them.
- Whether any G3 site nests formatters more than three deep.
- Whether a paged scroll container hands a fragmentainer to a probe (E5). Collapsed table borders. The cell's own
  layout, for how a stated height reaches the row. The two readings marked "the plan review's reading".

## §12. Earlier reviews

What each finding became is recorded where the finding was answered: for the review of draft 2
(handoff/layout/reuse-plan-review-662f785d2.md) in §12 of draft 3 (1f36eb053), with its requirements on K0/K1 in
§8.1's table; for the review of draft 3 (handoff/layout/reuse-plan-review-1f36eb053.md) in §12 of draft 4
(78d38ec51); for the review of draft 4 in the PM records, with the revision's report. One disposition of draft 4
is still open: P12, a pointer in the exit-gates plan for the optional field, is in the CI/tools owner's queue
through the PM.
