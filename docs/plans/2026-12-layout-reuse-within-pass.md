# Nested formatting contexts: a probe measures, and only a definitive layout places

Layout · umbrella plan, draft 3, 2026-12-23 · PM 2768 (the order is changed: "a probe does not place" first, kept
results later), PM 2767 (tables with a slot among their parts), PM 2744 (acceptance: linear in depth) · the
architect accepts the change of order as a stage (PM records,
handoff/architect/reviews/2026-12-layout-reuse-within-pass.md-198b30d2.md, the note after the plan review) · the
boundaries B1 to B7 are in handoff/architect/rulings/2026-12-23-kept-layout-result-boundaries.md ("the ruling") ·
receives slots `#11-nested-flex-grid-items-laid-out-twice` and `#11-nested-table-cells-laid-out-twice` · code read at
84a5a6b27 (main 78bb8351f merged; no file under crates/layout has changed since 184293d71, the base of draft 2).

Draft 2 (662f785d2) put a kept layout result at the centre. Its plan review (PM records,
handoff/layout/reuse-plan-review-662f785d2.md) found 16 defects, 8 of them in the kept result, and observed that two
rules without any kept state already give a count linear in depth. Draft 3 is built on those two rules. The kept
result stays as one section (§8) with the condition for opening it. §12 says what each finding became.

"Read" marks a fact taken from the source. "Measured" marks a number someone ran; its source is named. "Derived" marks
a number worked out and not run. "Model" marks a number that a script reproducing the call structure gave (PM
records, handoff/layout/reuse-count-model.py: 67 checks, among them the six measured numbers of main as controls).
No cargo command was run for this memo.

Words: a **content layout** of a box is one run of its formatter over its children (one run of `dispatch_inner`). A
**probe** is a layout whose input has `is_probe` set: its caller uses the returned box, and nothing it wrote survives
the pass. A **definitive** layout is one that is not a probe. A formatter's **measuring call** is the probe it sends
to learn an item's size; its **placing call** is the later layout of the same item at its final position. A
**measure** is one call of the intrinsic measure for a box (`compute_intrinsic_sizes` and its siblings): it returns
min-content and max-content sizes and lays nothing out. The **entry** is `dispatch_layout_child`. The **formatter
depth** of a box is the number of flex, grid and table containers among its ancestors.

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

**Acceptance of this stage (PM 2744, PM 2768).** For a nest of flex, grid and tables, the content layouts of a box
grow linearly with its formatter depth: at most depth + 1, outside the named exceptions of §5.3. Measures are at most
c·k(k+1)/2, where c is the number of measures a container's layout makes per item (1 in the model; each unit's plan
states its own). Every unit's tests count both (§7). "A constant number per box" (B7 of the ruling) is not withdrawn:
it is the target of K0/K1 (§8).

R1 and R2 are engine-defined: no specification says how often a box is laid out or what a discarded layout may
skip. So are the frame and `ProbeKind` (NEW) of §5.4, the entry's two layouts of a scroll container and grid's
`row_measurement`. The specifications decide only what a probe must return (§3).

**The order in one line (§6).** PR 5 → the flex baseline fix → K2 (flex); PR 4 → K2 (grid); PR 2 → K2 (tables).
"K2" names the unit that applies R1 and R2 to one formatter. K0/K1, the kept result, is not built now.

Not in scope: a kept layout result or kept contributions (§8; PM 2762 for contributions); `LayoutBox` positions
relative to the parent (PM 2763); reuse across passes; a cap on depth or on the passes of a search, which would
change results (PM 2711, kept by the ruling).

## §2. Coupled invariants

The work crosses every formatter, the probe flag, baselines and fragmentation. Five invariants hold at once.

- **N — A probe does not place** (R1), unless it was given a fragmentainer (§5.3, E5).
- **O — One probe per child per container layout** (R2), outside the exceptions named in §5.3. Asserted at the entry
  in debug builds (§5.4).
- **E — A probe answers as a placing layout would.** The size, the baseline and the propagated break values a probe
  returns equal those of the same layout with its placing calls made (§5.6). This is what lets a caller use a probe
  that did not place.
- **D — A definitive layout ends with its children laid out definitively.** No formatter returns from a definitive
  layout having laid a child out only as a probe (§5.5). With N, a child left on a probe has descendants that were
  never placed. Asserted in the same frame as O (§5.4).
- **S — The state after a pass is the state without R1.** Every component of every entity a definitive layout placed
  is equal, bit for bit, with R1 on and off: a definitive layout runs exactly as before, and what a probe wrote is
  overwritten by it (§7, case S1).

| Pair | Required intersection |
|---|---|
| N × O | Neither is enough alone: N with two probes per child is 2^(k+1) − 2; O without N is 2^k (§1, §4.2). |
| N × E | What a formatter computes after its placing calls and returns (a fallback baseline read from a placed item's stored box, static positions, break values) must come from the measuring calls instead, or the probe must place. §5.6 lists them per formatter. |
| N × D | Before R1 a definitive layout that ended on a probe left boxes at probe positions with their descendants placed. After R1 the descendants are not placed at all. D's defects are fixed before the first K2 (§5.5). |
| N × S | A probe writes fewer `LayoutBox`es than before, all of them overwritten by the definitive layout. Entities the definitive pass does not reach hold what the last probe wrote, with or without R1; that class exists on main and has its receiver (§5.5). |
| O × E | An item this call has not laid out, and whose baseline is needed, gets a layout for it: that layout is its one probe (§5.2). Reading the stored box of an item this call never laid out is the defect of §5.2. |
| O × D | The placing call of a definitive container is not a probe and does not count against O. |
| E × D, E × S, D × S, O × S | None beyond the above. |

## §3. Spec coverage map

The skeleton is from `.claude/tools/webref coverage-map`; quoted prose is from `.claude/tools/webref body`. No
specification says how often an engine lays a box out. The rows are the steps that make a formatter lay an item out
more than once, or that a probe must reproduce without placing.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS FLEXBOX 1 §9.2 Line Length Determination | "size the item into the available space using its used flex basis in place of its main size … If a cross size is needed to determine the main size (e.g. when the flex item’s main size is in its block axis …) and the flex item’s cross size is auto and not definite, in this calculation use fit-content as the flex item’s cross size" | the flex base size. For a main size on the inline axis it is a measure (PR 5); on the block axis it needs a layout, at the fit-content cross size (§5.1) | `collect_flex_items` | ✗ (PR 5 of the intrinsic plan) | yes |
| CSS FLEXBOX 1 §4.5 Automatic Minimum Size of Flex Items | content size suggestion | the 1px probe; runs only where the minimum is `auto` | `compute_automatic_minimum` | ✗ (PR 5) | yes |
| CSS FLEXBOX 1 §9.7 Resolving Flexible Lengths | the used main sizes | no layout; a probe runs it in full | `resolve_flexible_lengths` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | "Determine the hypothetical cross size of each item by performing layout as if it were an in-flow block-level box with the used main size and the given available space, treating auto as fit-content" | the measuring call; skipped where the item has a stated cross size (engine-defined shortcut, read) | `layout_items_cross` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | "If the flex item’s cross size changed as a result, redo layout for its contents, treating this used size as its definite cross size so that percentage-sized children can be resolved" | the placing call: a different question from the measuring call. Under R1 only a definitive container asks it | `relayout_item_at_position` | ✓ | yes |
| CSS FLEXBOX 1 §9.8 Definite and Indefinite Sizes | "If the flex container has a definite main size, then the post-flexing main sizes of its flex items are treated as definite" | why an item's inputs differ between two layouts of its container (a column measured at auto height, then placed at a stretched height) | `relayout_item_at_position` | ✓ | yes |
| CSS FLEXBOX 1 §8.5 Flex Container Baselines | "if any flex items in the startmost flex line have a baseline set along the main axis, take the baseline set from the first such flex item" | the container's baseline when no item is baseline-aligned; today read from the first item's stored box after placing (§5.2) | `layout_flex` | ✗ (the baseline fix) | yes |
| CSS GRID 2 §12 Grid Layout Algorithm | step 4: "Lay out the grid items into their respective containing blocks. Each grid area’s width and height are considered definite for this purpose" | the placing call | `position_items` | ✓ | yes |
| CSS GRID 2 §12.1 Grid Sizing Algorithm | step 2: "To find the inline-axis available space for any items whose block-axis size contributions require it, use the grid column sizes calculated in the previous step" | the measuring call for rows | `row_contributions` | ✓ | yes |
| CSS GRID 2 §12.1 Grid Sizing Algorithm | step 3: "if the min-content contribution of any grid item has changed based on the row sizes and alignment calculated in step 2, re-resolve the sizes of the grid columns … (once only)"; step 4: the same for rows | not built: `layout_grid` sizes columns, then rows, once (read). When built, step 4 measures the changed items a second time (§5.3, E3) | `layout_grid` | ✗ (PR 4's plan says where the block extent is got) | yes |
| CSS GRID 2 §12.5 Resolve Intrinsic Track Sizes | column contributions | the two width probes | `measure_item_content` | ✗ (PR 4) | yes |
| CSS GRID 2 §11.6 Grid Container Baselines | "if any grid items intersecting that track have a baseline set in the relevant axis at all, take the baseline set from the first such grid item in grid order" | the container's baseline; today read from an item's stored box after placing | `position_items` | ✗ (the baseline fix, grid part) | yes |
| CSS TABLES 3 §3.8.2 Computing Cell Measures | min-content and max-content width of a cell | the two width probes | `compute_column_widths` | ✗ (PR 2) | yes |
| CSS TABLES 3 §3.10.2 Row layout (first pass) | "cell heights are considered auto, their width … is forced to the widths and inner spacings of the columns they span" | the measuring call | `layout_table`, first cell loop | ✓ | yes |
| CSS TABLES 3 §3.10.2 Row layout (first pass) | "descendants of table cells whose height depends on percentages of their parent cell’s height … are considered to have an auto height if they have overflow set to visible, clip, or hidden or if they are replaced elements, and a 0px height if they have not" | **a defect against the specification**: the first loop gives the cell the table's stated height as its percentage basis, so a cell with a percentage height is definite and its percentage children resolve (read; §9.3) | `layout_table`, first cell loop | ✗ (slot of its own, §9.3) | yes |
| CSS TABLES 3 §3.10.6 Table-cell content layout (second pass) | "Once table-height distribution has concluded … the content of table-cells which contained descendants whose percentage heights were ignored or treated as 0px by the first-pass row layout rules … must undergo a second layout pass"; a user agent may instead "perform this second layout pass on table-cell content in all cases" | the placing call (always made, read) | `layout_table`, second cell loop | ✓ | yes |
| CSS MULTICOL 1 §7.1 Column Balancing: the column-fill property | `balance`: "Balance content equally between columns, as far as possible". §7 says a user agent "should try to minimize variations in column height"; neither gives a method, so the search is engine-defined | a probe, up to 10 trial passes and a last pass: the largest exception to R2 (§5.3, E4) | `fill_columns_balanced` | ✓ | yes |
| CSS POSITION 3 §4.1 Automatic Sizes of Absolutely-Positioned Boxes | an automatic block size is the fit-content size, which on the block axis is the content's extent | A1, the box's one probe, then A2, the placing call (§5.1) | `layout_absolutely_positioned` | ✓ | yes |
| CSS BREAK 3 §5.1 Breaking into Varying-size Fragmentainers | fragmentainer size may differ per fragment | why a probe that was given a fragmentainer places (§5.3, E5) | `compute_flex_fragmentation` | ✓ | no |
| CSS WRITING MODES 4 §7.3.1 Available Space in Orthogonal Flows | the block extent of an orthogonal box | a probe sent by the measure, outside R2's count (§5.3, E6) | `orthogonal_extent` | ✓ | yes |

**Breadth**: K=7 specs, M=20 entries over 17 sections (verified 2026-12-23: `.claude/tools/webref coverage-map`
with 16 of the sections reports "split default" at K≥6; the Position 3 and Multicol §7.1 headings by
`.claude/tools/webref heading`). **Split decision**: split. This memo is the umbrella;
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

Read at 978424cb5 for draft 2 and checked again at 84a5a6b27 (the functions named below, each call line). In
production every child layout goes through `dispatch_layout_child` (crates/layout/elidex-layout/src/layout/mod.rs).

| Id | Site | What it asks | Runs when |
|---|---|---|---|
| F1 | flex, `collect_flex_items` (crates/layout/elidex-layout-flex/src/helpers.rs) | the item's main size, by a probe at the container's width (1e6 for `flex-basis: content`) | the flex basis does not resolve |
| F2 | flex, `compute_automatic_minimum` (same file) | the min-content main size, by a probe at 1px | the minimum main size is `auto` and overflow is `visible` |
| F3 | flex, `layout_items_cross` (crates/layout/elidex-layout-flex/src/algo.rs) | the cross size at the used main size (the measuring call) | the item has no stated cross size |
| F4 | flex, `relayout_item_at_position` (same file) | the placing call | always |
| G1, G2 | grid, `measure_item_content` (crates/layout/elidex-layout-grid/src/helpers.rs) | the size at 1px and at the container's inline size | always; three times in a grid with a subgridded item |
| G3 | grid, `row_contributions` (same file) | the block size in the column span (the measuring call) | always; three times likewise |
| G4 | grid, `measure_in_area` (crates/layout/elidex-layout-grid/src/position.rs) | the item in its area, before alignment | for an item `start_input` rejects, or one aligned on a baseline; and only if the box kept from G3 fails a hand-written test (§5.3, E2) |
| G5 | grid, `position_items` (same file) | the placing call | always |
| T1, T2 | table, `compute_column_widths` (crates/layout/elidex-layout-table/src/helpers.rs) | the cell's width at 1px and at `f32::MAX / 4` | `table-layout: auto` |
| T3 | table, `layout_table`, first cell loop (crates/layout/elidex-layout-table/src/lib.rs) | the cell's height at its column width (the measuring call) | always |
| T4 | table, `layout_table`, second cell loop (same file) | the placing call | always |
| M1 | multicol, `probe_total_height` (crates/layout/elidex-layout-multicol/src/fill.rs) | the content's unconstrained height | a balanced fill |
| M2 | multicol, trial passes of `fill_columns_balanced` (same file) | whether the content fits a trial height; up to `MAX_BALANCE_ITERATIONS` = 10 | a balanced fill |
| M3 | multicol, last pass (same file) | the placing pass | a balanced fill with content taller than 0 (§5.5) |
| A1 | absolutely positioned box, `layout_absolutely_positioned` (crates/layout/elidex-layout-block/src/positioned/layout.rs) | the content's block size | the block size is auto |
| A2 | the same function, second call | the placing call | always |
| S1 | scroll container, `dispatch_layout_child` (engine-defined; no specification asks for it) | the padding box, to set the scrollport edges (`scroll_limits.measuring`) | a scroll container, where the layout above it is not already measuring |
| O1 | orthogonal box, `orthogonal_extent` (crates/layout/elidex-layout-block/src/intrinsic/mod.rs) | its extent on the parent's inline axis, by a probe | a measure reaches an orthogonal child, where the "no probe" mark is off |

Laid out once per layout of their parent: a block child, a float, an atomic inline, a multicol spanner, a table
caption.

F2 did not run in the measurement: it needs a minimum of `auto`, and elidex's initial `min-width` is 0, a defect
against CSS Sizing 3 §3.1.2 (Minimum Size Properties: initial value `auto`) with receiver `#11-min-size-initial-value-auto` (Owner L1, after PR 5; PM 2762). Draft 2 has
the detail.

### §4.2 The counts, by stage (model, with main as control)

Chains of one item per level, all sizes auto; the number is the content layouts of the innermost box.

| Stage | Flex | Grid | Tables | Flex and block alternating |
|---|---|---|---|---|
| main (measured; the model gives the same) | 3^d: 81, 6,561 | 4^d: 256, 65,536 | 4^d: 256, 65,536 | 3^(d/2): 9, 81, 729 |
| the width probes gone (PR 5, PR 4, PR 2), no R1 | 2^d: 16, 256, 65,536 | 2^d | 2^d | 2^(d/2) |
| R1 before the width probes are gone | F1 and F3: 2^(k+1) − 2 probes | 3 probes per layout: exponential | 3 probes per layout: 120 at depth 4, 9,840 at depth 8 | — |
| R1 and R2 (after each formatter's K2) | d + 1: 5, 9, 17, 25 | d + 1 | d + 1 | d/2 + 1 |

The third row is why each K2 comes after its formatter's intrinsic PR: R1 alone does not give the bound while a
container still sends two or three probes.

Measures, after K2: k(k+1)/2 for the box at formatter depth k (10, 36, 136, 300 at depth 4, 8, 16, 24), for flex,
grid, tables and mixes alike (model).

### §4.3 Why not the kept result first

Draft 2's order built the kept result (K0, K1) and added R1 as K2. The plan review showed that the kept result needs
eight corrections before it is sound (§12: F1 in part, F2 to F7, F16), and that K1 without R1 is exponential in the
stretch shape. R1 and R2 keep no state, so none of those apply. R1 is part of the final form in either order (PM
2763). So R1 goes first, and the kept result is decided on measurements (§8.2).

## §5. Design

### §5.1 Which probe is the one probe

| Formatter | The one probe | Holds after | What is left to settle |
|---|---|---|---|
| Flex, main axis on the item's inline axis (a row in horizontal writing) | F3 | PR 5, which replaces F1 and F2 by the measure | nothing |
| Flex, main axis on the item's block axis (a column in horizontal writing) | F1: the item's main size is a block extent, which only a layout gives | PR 5's plan, which must settle three things: (a) F1 stays for an item whose basis does not resolve, made at the item's cross size, stated or fit-content from the measure (Flexbox §9.2; today it is made at the container's width, read); (b) F3 goes: the hypothetical cross size is on the inline axis, stated or fit-content, and the measure gives it (Flexbox §9.4, "treating auto as fit-content"); (c) F2's block-axis minimum comes from the same F1 layout or from a rule the plan states, not from a second probe | if PR 5 leaves F1 and F3 both, a column is 2^(k+1) − 2 and K2 (flex) does not land for columns |
| Flex, an item this call has not laid out, whose baseline is needed | one layout for the baseline (§5.2) | the baseline fix | — |
| Grid | G3 | PR 4, which replaces G1 and G2 | G4 (§5.3, E2); the subgrid passes (E3) |
| Tables | T3 | PR 2, which replaces T1 and T2 | the first-pass percentage rule is a separate defect (§9.3). K2 (tables)'s plan also reads whether collapsed borders (CSS Tables 3 §3.7) make a second layout of a cell; not read here |
| Absolutely positioned box | A1 | now | positioned layout runs only in a definitive layout of the containing block's owner (read for flex, grid and table: `is_cb = !input.is_probe && …`), so a positioned box gets 1 probe and 1 definitive layout whatever its depth |
| Block container, float, atomic inline, caption | none: one layout per layout of the parent, a probe when the parent is one | now | — |

### §5.2 The baseline fix, before K2

Two reads of a stored box stand in the way (read, crates/layout/elidex-layout-flex/src/baseline.rs and lib.rs):

1. `read_item_baselines` reads the stored `LayoutBox` of every baseline-aligned item after `layout_items_cross`. An
   item with a stated cross size was skipped there, so the box read is one this call never wrote: the leftover of an
   earlier layout, at another size, or none. That is a defect on main (the plan review's F1).
2. The container's own baseline, when no item is baseline-aligned, is read from the first item's stored box after
   the placing calls ("Fallback: first item's own baseline"), as that box's absolute position minus the container's
   origin. Under R1 a probe has not placed that box.

The fix: baselines come from boxes this call was returned, never from a stored box. An item whose baseline is needed
and which this call has not laid out gets a layout for it; that layout is its one probe, so O holds. In a definitive
layout the placing call's returned box serves where the baseline is needed only after placing. The container's
baseline is the item's baseline plus the item's computed cross position, which also removes the dependence on
absolute position. Flexbox §8.5 takes "the first such flex item" that has a baseline set, where the code takes the
first item; the fix's plan decides whether it closes that difference or names it.

Receiver: `#11-flex-grid-baseline-fallback-reads-stored-box`, widened to include read 1 (§9.2). The flex part lands
before K2 (flex). Grid has the same fallback (`position_items`, read) and gets its part before K2 (grid).

### §5.3 The exceptions to R2, with their counts

An exception at one level multiplies the probes that level sends, once; everything below adds as before. A level at
formatter depth j that sends two probes adds j + 1 content layouts to every box below it (model: 14 against 9 for a
box at depth 8 below such a level at depth 4). An exception at every level of a chain is exponential. So each row
says how often it can repeat.

| | Exception | Probes of one child per container layout | Can it chain? | Receiver |
|---|---|---|---|---|
| E1 | Flex with a block main axis, until PR 5's plan settles it (§5.1) | 2 (F1, F3) | yes | PR 5; K2 (flex) does not cover columns before it |
| E2 | Grid, G4 where the box kept from G3 cannot answer: the item has a percentage block size, minimum or maximum, or is subgridded, or has an auto block size with a stretched assignment, and `start_input` rejected it or it is baseline-aligned | 2 (G3, G4) | yes, by nesting such items | `#11-kept-layout-result-shapes-above-constant` |
| E3 | Grid with a subgridded item: sizing runs up to 3 passes, each with G3 (read, `max_passes`). CSS Grid 2 §12.1 steps 3 and 4, when built: an item whose min-content contribution changed with the row sizes is measured again in step 4, "once only" | 3 (4 with G4) for subgrid; 2 for steps 3 and 4 | yes | the same slot; steps 3 and 4 are PR 4's to place |
| E4 | Balanced multicol: a block child of a column | 11 (M1 and up to 10 of M2) | yes: nested balanced multicol is 12^d on main (the multicol plan's measurement) | the same slot (§9.1) |
| E5 | A probe that was given a fragmentainer places, because fragmentation reads the placed items. Its items get the measuring and the placing call, both probes. The items themselves get no fragmentainer (`fragmentainer: None` in F3, F4, T3, T4; read), so R1 holds again below them | 2 | only together with E4: a flex, grid or table box that is a block-level child of a column, in a trial pass | the same slot |
| E6 | An orthogonal box: the probe O1 comes from a measure, not from a container's layout. It gets one content layout per measure that reaches it, so k(k+1)/2 for one such box at depth k. A chain that alternates writing modes doubles per level (4,096 at 12 levels, measured for `#11-orthogonal-atomic-chain-doubles-layout`) | not counted by R2 | yes | `#11-orthogonal-atomic-chain-doubles-layout`, with PR 4 (§9.2) |
| E7 | A scroll container: the entry lays it out twice, first with `measuring`. This is the entry's own layout, not a request from a formatter | not counted by R2 | adds, see below | none: stays |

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

So M(k) = 1 + k(k+3)/2 and the total is k²/2 + 5k/2 + 3: 14 at depth 3, 44 at depth 7, 152 at depth 15 (model).
It **adds and does not multiply**: each level adds a term linear in depth, so a chain of scroll containers is
quadratic. A single scroll container at depth j adds j + 1 to every box below it.

### §5.4 R2 as an invariant

Count tests see only their fixtures. R2 is also asserted where it can be seen for every tree: at the entry, in debug
builds.

- `dispatch_inner` opens a frame for the duration of one content layout. Every request that arrives at
  `dispatch_layout_child` with `is_probe` set is counted in the innermost open frame, under its child: the
  measuring calls (F1, F3, G1 to G4, T1 to T3, A1, M1, M2, O1) and a child laid out as a probe because its parent
  is one (a block child of a probe; one request). A probe the entry makes itself (S1) is not a request and is not
  counted.
- Each request carries a `ProbeKind` (NEW), a closed enum: the ordinary measuring call, and one variant per
  exception of §5.3 (the flex block-axis probe before PR 5 settles it, the width probes before PR 4 and PR 2, G4,
  the subgrid passes, the multicol passes, the placing call of a fragmented probe, the orthogonal probe). The
  assertion is: at most one ordinary probe per child per frame, and at most the stated count for each named kind.
- **D in the same frame** (the architect's condition 2). When a frame of a definitive layout closes, every child
  that received a probe in it has also received a definitive request in it. A probe of a named kind may be
  exempt; §5.5 lists the kinds that need it today. This does not replace the search of §5.5: it sees a child that
  was probed and not placed, not a child that got no request at all.
- So the list of variants is the list of exceptions. A unit that removes an exception deletes its variant, and a new
  repeat cannot be added without adding a variant with a count and a receiver.

The first K2 to land carries the frame, the enum and the assertion (§6); its plan chooses the form (a field of `LayoutInput` or a
scoped call around the request, and whether it exists in release builds). A formatter called directly by a test
opens no frame and is not asserted.

### §5.5 Definitive exits

D must hold before R1, because R1 turns "left at probe positions" into "children never placed".

| Exit | Today (read) | Unit |
|---|---|---|
| `fill_columns_balanced` returns after M1 when the content's total height is 0 or less | A definitive balanced multicol ends with its children laid out only as a probe. A probe writes no `InlineFlow` and no fragment (read: the flow write is gated on `!env.is_probe`), so a child of zero height with overflowing content, for example a `height: 0` block holding text, loses its lines on main (derived, not run). After R1 a flex child there would also leave its items unplaced | **the definitive-exit fix**, a small PR of its own before K2 (flex) (PM 2775): the last pass runs also when the height is 0. Slot `#11-multicol-balanced-fill-ends-on-probe` (Owner Layout, Re-eval-date 2027-02-28, Trigger: the PR before K2 (flex); PM 2775). Its red test is the `height: 0` case, and that test must first confirm the defect on main, which is derived here and not run |
| Content past multicol's overflow-column cap, and entities no definitive layout reaches | they hold what the last probe wrote | exists on main; receiver `#11-layout-box-retained-after-display-none` (Owner Layout; L1 writes it), which removes at the end of `layout_tree` the box of every entity no definitive placement marked. Not a prerequisite: R1 changes which stale box such an entity holds, not whether it holds one |
| `layout_table` returns before its second caption loop for a table without cells | a bottom caption is not laid out at all | outside this plan: slot `#11-table-bottom-caption-dropped-without-cells` (PM 2764); R1 does not change it |
| `MAX_LAYOUT_DEPTH` | children past the limit are not laid out, probe or not | a limit; unchanged |

**The kinds exempt from D's assertion today** (read at 84a5a6b27):

| Kind | Why the probed child gets no definitive request in the same frame | Needed |
|---|---|---|
| the orthogonal probe (O1) | it is sent by a measure, which recurses: the box can be a deeper descendant of the frame's entity, and its definitive layout arrives in its own parent's frame | yes |
| multicol content past the overflow-column cap | `fill_columns_sequential` stops at `MAX_OVERFLOW_COLUMNS` (1000) in the last pass too, while M1 has probed every child | yes; its receiver is the retained-box slot of the table above |
| a balanced multicol whose content has height 0 | the return after M1 | no: the definitive-exit fix lands first, and the assertion is then its regression test |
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
   scroll container.
2. **Every read after the placing calls is accounted for.** The plan lists what its formatter computes after placing
   and returns or uses: stored-box reads (in production code of the flex crate the two of §5.2, in the grid crate the
   fallback baseline, in the table crate none, in multicol's fill two; read, by a search for `LayoutBox` reads in
   each crate), `collect_abspos_static_positions`, fragmentation, `fill_rows`. Each is moved before placing,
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
| **Flex baseline fix** | §5.2 for flex | nothing; before K2 (flex) | unchanged |
| **Definitive-exit fix** | §5.5, the multicol return | nothing; before K2 (flex) | unchanged |
| **K2 (flex)** | R1 for flex; count tests. As the first K2 to land (expected) it also carries the frame, `ProbeKind` (NEW) and the two assertions of §5.4 (R2 and D), and the counters of §7 for all entities; if another K2 lands first, that one carries them | PR 5, the two fixes | flex d + 1; measures d(d+1)/2 |
| Writer-removal PR | grid's two style writers go, after a check that they change no value: `blockify_item_styles` and `save_descendant_styles` / `restore_descendant_styles` (§9.4) | nothing | unchanged |
| PR 4 (intrinsic plan) | grid items measured: G1 and G2 go | as that plan says; the writer-removal PR | grid 2^d |
| **Grid baseline fix** | §5.2 for grid | nothing; before K2 (grid) | unchanged |
| **K2 (grid)** | R1 for grid; E2 and E3 as named kinds; count tests | PR 4, the grid baseline fix | grid d + 1; a mix of flex and grid d + 1 |
| PR 2 (intrinsic plan) | T1 and T2 go | as that plan says | tables 2^d |
| **K2 (tables)** | R1 for tables; count tests | PR 2 | tables d + 1; any mix of the three d + 1 |
| **The counter for real sites** | §8.2: the counts of layouts, measures and boxes of one pass outside tests, behind a feature that is not compiled by default, written out through the diagnostic output that already exists (PM 2776) | K2 (tables) | unchanged |
| **The measurement** | §8.2 | the counter; K2 (tables), or 2027-02-28 if that comes first | — |
| K0, K1 (the kept result) | §8 | not built; opened by the PM on §8.2 | target: a constant |

Every unit's owner is Layout. Each unit marked bold has its own plan and `/elidex-plan-review`.

Not prerequisites of any K2 (PM 2768; the architect's note): the stack unit
(`#11-block-stack-cursor-absolute-coordinates`, in code) and the writer-removal PR. Both served the kept result
(sizes independent of position; layout writes no render input). Each goes ahead for its own reason: a defect fix,
and the removal of writes no one reads. The writer-removal PR stays a prerequisite of PR 4, for grid's two style
writers only (PM 2762, PM 2768). BX-2b and BX-4 are not prerequisites of this stage either (§9.4).

Files and branches the units meet (each unit's plan checks them at its base):

- **Files over 1000 lines** (the touch-time split rule): `.claude/tools/render_constructs_ratchet.py` (1,111) and
  its test file, which the writer-removal PR extends (§9.4), and
  crates/layout/elidex-layout-multicol/src/tests/mid_break_flow.rs (1,272), if the definitive-exit fix puts its test
  there. The unit's plan judges whether there is a real seam and, if so, splits in a commit of its own first.
- **Open branches in the same code**: `l1-calc-nested-comparisons` and `bx1-document-root` (named by the plan
  review; not read here).

Until a formatter's K2 lands, a nest that contains it keeps that formatter's factor per level (the second row of
§4.2's table, or the first before its intrinsic PR). The bound d + 1 is for nests all of whose formatters have their
K2.

## §7. Tests

The counters live in elidex-layout beside `TRACK_TOTAL`, and in elidex-layout-block beside `MEASURES`. Both count
one tracked entity today (read); K2 (flex) makes them count every entity: content layouts (runs of `dispatch_inner`,
probe and definitive apart) and measures (calls of a measure entry).

**Every formatter's K2 carries these**, for its formatter, with one item per level and again with a second child per
level (a block with one line):

| Case | Tree | Expected (model), for the box at formatter depth k |
|---|---|---|
| C1 | the formatter nested 4, 8 and 16 deep, auto sizes | k probes and 1 definitive layout, for every box; innermost 5, 9, 17. Measures at most c·k(k+1)/2: 10, 36, 136 for c = 1 |
| C2 | mixed nesting: the formatter alternating with block, 16 deep; and with every formatter whose K2 has landed (flex in grid in table, 16 deep, from K2 (tables)) | block levels add nothing: 9 for flex and block; 17 for the mix of three |
| C3 | stretch at every level (a taller sibling per level); percentage block sizes at every level, under a root with a stated height so that they resolve | the same counts: without kept results neither shape changes how many layouts run |
| C4 | each exception of §5.3 the formatter has, once at depth 4 of an 8-deep chain, and at every level of a 4-deep chain | its stated count: one two-probe level at depth 4 gives 14 for the innermost of 8; at every level 2^(k+1) − 2 probes. Pinned as measured shapes, each with its receiver |
| C5 | a scroll container at depth 4 of an 8-deep chain; every level a scroll container, 8 deep | 9 + 5 = 14 for the innermost; 1 + k + 1 + k(k+3)/2 for every box |
| S1 | state: every fixture of C1 to C5 and the formatter's existing suite, on two fresh DOMs, R1 on and off | every component of every entity a definitive layout placed is equal: children, `ComputedStyle`, `LayoutBox`, `InlineFlow`, `InlineClientRects`, `MulticolInfo`, the fragment store |
| E | §5.6, point 1 | equal |
| A | a `#[cfg(test)]` formatter that sends two ordinary probes to one child | the R2 assertion of §5.4 fires |
| DA | a `#[cfg(test)]` formatter that, in a definitive layout, probes a child and returns without a definitive request to it; the same with the probe marked as an exempt kind | the D assertion of §5.4 fires; with the exempt kind it does not |

Flex's C1 runs for rows and for columns. Before any K2, the same counters record main's numbers for the fixture
(3^d, 4^d), so each PR shows its own fall.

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
| M15 | The block-basis flag follows CSS Sizing 3 §5.2.1 (Intrinsic Contributions of Percentage-Sized Boxes): a percentage against an indefinite size behaves as `auto`, so a layout that met only such percentages has read "absent" (F3). The shapes where the basis is really read at every level have their receiver in `#11-kept-layout-result-shapes-above-constant` |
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
unit of its own, after K2 (tables) and before the measurement (§6; Owner Layout), builds the same three counts
outside tests:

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
| a shallow page: a header flex with a nav flex, a grid of 12 cards each a flex with a footer flex of two buttons, an article of 30 blocks, a footer grid; 175 boxes, formatter depth at most 3 | 6.5 | 4.9 | 1.5 |
| 40 leaves under 1, 2, 3, 4, 6 nested flex containers | 2.9, 5.7, 9.3, 13.8, 25.0 | 2.9, 4.8, 6.6, 8.4, 11.9 | 0.5, 1.0, 1.5, 1.9, 2.9 |
| a mixed chain 8, 16, 24 deep | 18.3, 57.0, 117.0 | 9.0, 17.0, 25.0 | 2.7, 5.3, 8.0 |

**The thresholds** (adopted by PM 2775). Open K0/K1 when any one holds. The PM's starting values are kept where
the model supports them and replaced, with the reason, where it does not.

1. **On a G3 site, (layouts + measures) ÷ boxes is above 10**, for any of the first five sites recorded. The PM's
   starting value was 4. The model gives 6.5 for an ordinary shallow page and 5.7 for content under two nested flex
   containers, and kept results would bring those only to 4.9 and 4.8: a threshold of 4 opens K0/K1 on a healthy
   page that K0/K1 would not bring under 4. Above 10 means content sits under more than three formatters on
   average (9.3 at three levels, 13.8 at four), which is where kept results begin to save more than a third. The
   maximum per box of layouts and of measures is recorded with it.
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
   site** (the PM's value, unchanged).

If none holds, the slot stays open with the measurement appended and a new Re-eval-date, and B7 stays a target.

## §9. Other plans and slots

### §9.1 The multicol plan

docs/plans/2026-12-multicol-balance-memo.md (on main since #1164) stays on hold (PM 2768). Nested balanced multicol
is exception E4: 12^d on main, untouched by this stage, since a column's children are probed up to 11 times per
fill. Its receiver is `#11-kept-layout-result-shapes-above-constant`, and through it K0/K1 of this umbrella. If it
has to be fixed before K0/K1 open, what gets built is K0/K1; that plan's remembered search outcome is not revived
as a mechanism of its own (the architect's condition (d); to do otherwise goes through the PM to the architect).
That plan's header, §1 and its two repeats of the premise corrected in §9.4 are corrected on this branch: it no
longer says it lands after BX-2b, and the duties PM 2729 gave it (O1, O2) lapse with its components.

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
| `#11-multicol-balanced-fill-ends-on-probe` (new, PM 2775) | the definitive-exit fix (§5.5) | 2027-02-28 |
| `#11-table-first-pass-percentage-height-basis` (new, PM 2775; §9.3) | its own fix; triggered by PR 2 or K2 (tables) | 2027-02-28 |

**Widened text, `#11-kept-layout-result-shapes-above-constant`** — open, Owner Layout, Re-eval-date 2027-02-28.

> After "a probe does not place" (docs/plans/2026-12-layout-reuse-within-pass.md, units K2) a box at formatter depth
> k has k + 1 content layouts and k(k+1)/2 measures per pass. This slot holds what is above a constant per box:
> (1) that linear and quadratic part itself; (2) the shapes that stay exponential: (a) nested balanced multicol, up
> to 11 probes of a column's child per fill, 12^d; (b) a chain that alternates writing modes, one probe per measure
> of an orthogonal box, with `#11-orthogonal-atomic-chain-doubles-layout` until PR 4 decides; (c) grids with a
> subgridded item, up to 3 sizing passes, and CSS Grid 2 §12.1 steps 3 and 4 when built; (d) nested grid items for
> which `measure_in_area` cannot use the box kept in `row_measurement`; (e) a flex, grid or table box laid out as a
> probe with a fragmentainer, which places; (3) grid's `row_measurement`, an existing reuse inside one formatter
> under a hand-written condition. Receiver: units K0 and K1 of that umbrella (§8), a layout result kept on the
> entity with the inputs it read, with B7 of the architect's ruling (a constant number of content layouts per box)
> as their target. If one of these has to be fixed earlier, that mechanism is what gets built; no formatter gets a
> memory of its own. Trigger: the measurement of §8.2 at the landing of K2 (tables) or on 2027-02-28, whichever is
> earlier; or one of the shapes of (2) found on a real site.

**Widened text, `#11-flex-grid-baseline-fallback-reads-stored-box`** — add to the existing text:

> Also: `read_item_baselines` (elidex-layout-flex baseline.rs) reads the stored box of every baseline-aligned item,
> and an item with a stated cross size was not laid out by this call, so the box is the leftover of an earlier
> layout. Direction: baselines come only from boxes returned to this call; an item not yet laid out whose baseline
> is needed gets one layout for it. The flex part lands before K2 (flex) of the layout umbrella, the grid part
> before K2 (grid): under "a probe does not place" there is no placed box to read.

### §9.3 A new slot: the first pass of table rows

**Proposed text, `#11-table-first-pass-percentage-height-basis`** — open, Owner Layout, Re-eval-date 2027-02-28.

> CSS Tables 3 §3.10.2 (Row layout, first pass): "cell heights are considered auto", and descendants of a cell whose
> height depends on a percentage of the cell's height "are considered to have an auto height if they have overflow
> set to visible, clip, or hidden or if they are replaced elements, and a 0px height if they have not". In
> `layout_table` (elidex-layout-table lib.rs) the first cell loop gives the cell the table's stated height as its
> block-axis percentage basis and containing-block height, so a cell with a percentage height is definite in the
> first pass and its percentage children resolve against it; a table without a stated height gives them no basis,
> and the 0px case is not built (read at 84a5a6b27, not run). A defect against the specification. Not read: whether
> the second loop meets the condition of §3.10.6 for resolving percentages against the cell's used height.
> Trigger: PR 2 of the intrinsic plan or K2 (tables) of the layout umbrella, whichever touches the first cell loop
> first; neither changes this behaviour.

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
  cell F5 and §9. They are corrected on this branch, in the same commit as this draft. A code comment repeats it
  (`LayoutAfterWalk` in elidex-layout-table's fixup.rs: "BX-2b deletes them"); it is corrected by the next PR that
  touches that file.

## §10. Decisions

### §10.1 Decided

| Decision | By |
|---|---|
| The centre is R1 and R2; acceptance is content layouts linear in depth; B7 is the target of K0/K1 | PM 2768, PM 2744; the architect accepts it as a stage |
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
| The definitive-exit fix goes ahead as a small PR although the multicol plan is on hold; its `height: 0` red test first confirms the defect (was O4) | PM 2775 |
| BX-2b removes table layout's own fixup calls for tables the walk did not leave out; the call in `dispatch_inner` and the exception go with BX-4 (was O5) | PM 2775 |
| The architect's second structure review (PM records, handoff/architect/reviews/2026-12-layout-reuse-within-pass.md-4eee957b.md) is PASS with three conditions, all adopted: (1) the counter for real sites is a small unit of its own after K2 (tables), behind a feature not compiled by default, with its output on the existing diagnostic output and as an optional field of the G3 record; with no G3 site open by the measuring date, conditions 2 and 3 decide and condition 1 moves to the day G3-2's first five records are complete, at the latest 2027-04-30 (§8.2); (2) D is asserted in the same frame as R2 (§5.4, §5.5); (3) one keeping mechanism with two kinds of answer (§8.1) | PM 2776 |

### §10.2 Open

None. O1 to O5 of draft 3's first commit were decided by PM 2775 (§10.1); O6 is answered by §12.

## §11. What was checked, and what was not

Checked at 84a5a6b27 by reading, on 2026-12-23:

- The entry: `dispatch_layout_child` (the scroll container's two runs of `dispatch_inner`, the copy of the input for
  the measuring run) and the fixup call in `dispatch_inner`.
- Flex: `collect_flex_items` and `compute_automatic_minimum` (F1, F2 and their inputs), `layout_items_cross` (the
  skip for a stated cross size), `relayout_item_at_position`, `read_item_baselines`, `compute_line_baselines`, and
  `layout_flex` from `position_items` to its end (fragmentation, the fallback baseline, the positioned step).
- Grid: `measure_item_content`, `row_contributions`, `measure_in_area` with the `row_measurement` condition,
  `start_input`, `position_items` with its fallback baseline, the sizing loop of `layout_grid` and `max_passes`.
- Tables: both cell loops of `layout_table` and their inputs, `cell_box::assignment` and `fill_rows`, the measure
  closure of `compute_column_widths`; `fixup`'s assertion, `walk_leaves_out` and `fixup_table`.
- Multicol: `fill_columns_balanced` whole; the input of `probe_total_height`.
- `orthogonal_extent`; the two calls of `layout_absolutely_positioned`; the float's one call; `LayoutInput::probe`.
- Specifications, with `.claude/tools/webref`: every section number and title of §3 (`heading`), and the quoted
  prose (`body`).
- The counts: by the model script, whose controls are the six measured numbers of main and the three of the
  alternating chain.

Not checked:

- Nothing was run. The counts after each unit are the model's; the model has one measure per item per container
  layout, which PR 5, PR 4 and PR 2 have yet to make true.
- "Read" facts taken over from draft 2 and not read again: that every caller of positioned layout other than flex,
  grid and table is gated on `!is_probe`; the callers of fragmentation in grid and table beyond their call lines.
- The cost of a measure visit against a content layout. §8.2's time estimates rest on main's measured times and an
  assumed ratio; the measurement replaces them.
- The `height: 0` case of §5.5 is derived from the gate on `InlineFlow`, not run.
- Whether any G3 site nests formatters more than three deep.

## §12. What each finding of the plan review became

The 16 merged IMP findings of handoff/layout/reuse-plan-review-662f785d2.md:

| | Finding | Disposition |
|---|---|---|
| F1 | flex reads the stored box of a baseline item with a stated cross size that this call never laid out | **Fixed**: §5.2, the baseline fix before K2 (flex); slot widened (§9.2). Its kept-result half is a requirement in §8.1 |
| F2 | a definitive multicol ends on a probe | **Fixed**: §5.5, the definitive-exit fix before K2 (flex). Requirement in §8.1 |
| F3 | no rule for an input read as `None` | **Moved** to §8.1 as a requirement |
| F4 | a formatter's reads of inputs it built land in its own record | **Moved** to §8.1 |
| F5 | private fields are readable inside the same crate | **Moved** to §8.1 (a leaf module) |
| F6 | `LayoutEnv`'s `viewport` and `scroll_limits` are an unrecorded path | **Moved** to §8.1 |
| F7 | eviction at 4 multiplies with depth; K1 alone is exponential in the stretch shape | **Moved** to §8.1 (no eviction; K1 only after every K2). The intermediate state no longer exists in the order of §6 |
| F8 | for a flex column, F1 is not settled as removed by PR 5 | **Fixed**: §5.1 (F1 stays as the one probe, F3 goes; what PR 5's plan must settle), §5.3 E1 |
| F9 | tables before PR 2 are 6, not 4 | **Fixed** by removing the claim: no count is stated for kept results before PR 2. K2 (tables) comes after PR 2; before it R1 leaves three probes per layout (§4.2) |
| F10 | the fixture C6 does not make the percentage shape | **Fixed** for this stage: §7 C3 puts a stated height at the root, and the expected count does not depend on percentages. Requirement in §8.1 |
| F11 | a column in a stretched row: the inner item's main size differs between the two layouts | **Fixed**: §3 (Flexbox §9.8 row), §5.6 point 5. Requirement in §8.1 |
| F12 | Grid §12.1 steps 3 and 4 and §12 step 4 are missing | **Fixed**: §3; §5.3 E3 |
| F13 | the tables first-pass rule differs from the code | **Fixed** as a named defect: §3, slot text in §9.3 |
| F14 | the second pass of cells is §3.10.6, not §3.10.3 | **Fixed**: §3 |
| F15 | "the dispatch fixup writes nothing in production" is false | **Fixed**: §9.4; the BX-2 plan corrected on this branch |
| F16 | "nothing between K0 and K1" against the order tables; the BX-0 census row | **Fixed** for the order (§6: K0/K1 are after every K2 and adjacent). The census row is a requirement in §8.1 |

The architect's conditions on the change of order: (a) the bounds and quadratic measures, §1 and §7; (b) quantities,
thresholds and a date, §8.2; (c) B7 kept as the target, §1 and §8; (d) one receiver naming K0/K1, §9.1 and §9.2;
(e) `row_measurement`, §5.3. The architect's list of what the centre could miss: quadratic measures §1; the
baseline of an item with a stated cross size §5.2; the scroll container §5.3; a probe with a fragmentainer §5.3 E5;
orthogonal boxes §5.3 E6; grid's re-measuring and flex columns §5.3 E3 and §5.1; the assertion §5.4.

**The 25 MIN findings** (28 with overlaps merged; M1 to M25 of the same report, numbered against draft 2):

| | Finding | Disposition |
|---|---|---|
| M1 | the entry's copy and compare must live in elidex-layout-block | **Moved** to §8.1 |
| M2 | a relative offset in percent reads `basis.size` | **Moved** to §8.1 |
| M3 | S1 calls `dispatch_inner` directly; flags, and whether it uses a kept result | **Moved** to §8.1. For this stage §5.4 says S1 is not a counted request |
| M4 | no list of the entries that open a pass; `layout_page_entry` has a caller in elidex-render | **Moved** to §8.1 |
| M5 | what a probe writes: add `MulticolInfo`, drop `ColumnFlowSlice` | **Fixed**: §7, S1 lists `MulticolInfo` and not `ColumnFlowSlice` |
| M6 | no unit delivers the baseline slot that K2 waits for | **Fixed**: §6, the flex and the grid baseline fix |
| M7 | two slots without Trigger and Re-eval-date | **Fixed**: §9.2, §9.3, §5.5 |
| M8 | the slots are not in the ledger | **Rejected** as a change to this memo: the ledger is the PM's. PM 2775 registers them (§10.1) |
| M9 | the bottom caption of a table without cells has no slot ID | **Fixed**: §5.5, `#11-table-bottom-caption-dropped-without-cells` |
| M10 | re-measuring under border collapse ("Tables §9.4 step 4") | **Rejected** as cited: CSS Tables 3 has no §9.4 (`.claude/tools/webref heading css-tables-3 9.4` finds none). The question itself is given to K2 (tables)'s plan in §5.1, against §3.7 |
| M11 | missing specification rows: F1, A1 / A2, O1; S1 is engine-defined | **Fixed**: §3 (Flexbox §9.2, Position 3 §4.1, Writing Modes 4 §7.3.1), §4.1 (S1) |
| M12 | say that the new items are engine-defined | **Fixed**: §1 |
| M13 | cite CSS Sizing 3 §3.1.2 for the minimum size | **Fixed**: §4.1 |
| M14 | the wording for Multicol §7 and §7.1 | **Fixed**: §3 |
| M15 | the rule of Sizing 3 §5.2.1 and its receiver | **Moved** to §8.1; the row left §3 because this stage reads no percentage basis differently |
| M16 | `#11-multicol-nested-balance-exponential` needs a line too | **Fixed**: §9.2 |
| M17 | other places of the BX-2 plan (§4.1, the class A row, K8, R5, the fixture of §7.6) | **Fixed** on this branch: K8's deletion is the writer-removal PR's in the class A row, §6 (K8), R5 and that plan's §11; §4.1 and §7.6 were corrected with draft 3 |
| M18 | small corrections to the multicol plan on main | **Fixed** on this branch: its header, §1, and the two repeats of the fixup premise (§9.1) |
| M19 | the intrinsic plan's D5 "waits for BX-2b and BF-2", and its §7.2 | **Fixed** on this branch: both now give the rule of §8.1 (BX-2b for ordinary tables, BX-4 for tables with a slot among their parts) |
| M20 | files over 1000 lines | **Fixed**: §6 |
| M21 | "five crates" is six | **No longer applies**: the sentence was about K0 editing every `LayoutInput` literal, and draft 3 does not state a number of crates. K0's plan counts them |
| M22 | name the open branches `l1-calc-nested-comparisons` and `bx1-document-root` | **Fixed**: §6 |
| M23 | later Re-eval-dates for the two received slots | **Fixed**: §9.2 |
| M24 | the Owner of `#11-layout-box-retained-after-display-none` is Layout; L1 writes it | **Fixed**: §5.5 |
| M25 | the caption slot in the unit and slot tables | **Fixed**: §9.2, §5.5. It is not a unit of this umbrella, so §6 has no row for it |

The three MIN-level points the architect's review sent to the plan review are in §8.1's last row.
