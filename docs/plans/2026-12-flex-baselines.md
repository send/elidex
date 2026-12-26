# The flex baseline fix: which item's baseline a flex container uses, and where it reads it

Layout · per-PR plan, draft 5, 2026-12-25 · PM 3007, 3014, 3020, 3026, 3028, 3031, 3033, 3066 · the flex half of
`#11-flex-grid-baseline-fallback-reads-stored-box`, and `#11-column-flex-item-height-always-definite`

**Base**: crates/layout at main 5d001d138 (#1217, the row-height PR). **Above it**: the umbrella,
docs/plans/2026-12-layout-reuse-within-pass.md at 9bc8d2f0a on branch `layout-k2-flex-plan`. **After it**: K2 (flex),
docs/plans/2026-12-k2-flex-plan.md at 8cbc053ef on that branch, which calls three functions of this unit (§4.3).
**On main before FB-1** (§7.2): geometry PR 2, the flexible lengths of §9.7, the PR of collapsed items, and two grid PRs
with a plan of their own (PM 3066): the **flexible-rows PR**, for flexible tracks in an indefinite space, and the
**grid-limits PR**, for `min-height` and `max-height` of a grid container.

**On main at a132c6239**: geometry PR 2 (#1240, 104800cf0), the flexible lengths (#1235, 962969f31), collapsed items
(#1231, b1c27561e), the grid-limits PR (#1303, 35c051161), the flexible-rows PR (#1307, f85794d99), and of this plan
**FB-B** (#1245, 8b1cd0c6c), **FB-1** (#1357, f2e59927b) and **FB-M** (#1359, a132c6239). Sections 1, 4 and 5 keep the
text they were accepted with, "main" in them is the main they name; what has moved since is said in §4.2 (places 3 and
4, FB-M), §7 and §8.

**Words.** "Read" is a fact taken from the source at the base. "Derived" is worked out and not run. `(NEW)` marks a
name that does not exist yet. F1 is the request for an item's main size, F2 the one for its automatic minimum, F3 the
one for its cross size, F4 the placing call. A **baseline row** is a row with `align-items: baseline`, a **centre row**
one with `align-items: center`. **T** is a block with one line of text, 20px high, baseline 15px below its top; **T2**
is the same at twice the size, 40 and 30. **I** is a centre row with `padding-bottom: 10px` that holds one empty block,
30px by 30px. **M** is an item with `flex: 1 0 auto`, 100px wide, in a column with `min-height: 300px`: its height, 300,
is known and not definite. **P** is a box with `position: absolute; width: 100px; min-height: 300px`, the same.

## §1. What changes

A flex container takes its items' baselines from their stored `LayoutBox`. Two of these boxes are not this call's
answer: an item with a stated cross size is not laid out before its box is read, and the container's own baseline is
the first item's stored position, a relative offset included, minus the container's origin. And four places decide by
four conditions whose baseline counts, one of them the sign of a number. After this unit:

- every baseline comes from the `LayoutOutcome` of a request this call sent, or is synthesized from sizes;
- items of one line share a baseline only if they have the same block flow direction (CSS Align 3 §9.2);
- one function works out a line, and three functions, which K2 (flex) calls too, answer the questions (§4.3);
- the height of a column's item is definite only where Flexbox §9.8 says so (§4.2);
- a formatter that needs a height and not a percentage asks whether the height is known, not whether it is definite;
- a balanced column is as high as its tallest content, but for the cases that §4.2 names.

**ECS check.** A `LayoutBox` is a component that the definitive layout writes for the systems after layout. A layout
call that reads it back takes a fact of an earlier call for its own. This unit removes those reads and adds no component
and no table keyed by entity.

## §2. Coupled invariants

- **R — Returned, not stored.** A baseline is in the outcome of a request this call sent, with the padding and border it
  is measured across (collapsed table borders differ from the style's), or is synthesized from computed sizes.
- **P — Positions are arithmetic.** Every item's position and size are computed without a request.
- **A — One axis.** Flex uses an answer as the distance of a horizontal baseline from the top of the content box, and
  only where the baseline needed is horizontal; elsewhere there is none. (A block, grid or table in a vertical writing
  mode can itself answer a number of the other axis. Flex cannot tell; that is the axis slot, §8.)
- **F — One function.** Line sizes, alignment and the container's baseline rest on one function per line. No call site
  has a condition of its own.
- **G — A group shares, not a line.** Participating items of one line share a baseline if their block flow directions
  are compatible. One function answers that. Each group stands by itself.
- **V — Items, not signs.** A line has a group because it has an item of it; the group's shared baseline may be ≤ 0.
- **C — No request twice.** Under a probe, an item that was sent its placing input is not sent it again.
- **D — Two questions, one place each.** "May a percentage resolve against this height" and "is this height known" are
  asked separately. Who assigns a size says which of the two holds; F3 and the placing input take the definiteness of an
  item's main size from one function.

| Pair | Required intersection |
|---|---|
| R × P | The container's baseline needs the item's offset and the edges its answer came with. P gives the offset, so no stored position is read. |
| R × A | An item that was asked and has no baseline answers `None` and is synthesized; a stored number cannot fill in. |
| R × F | The functions take the answers read so far as arguments. None reads a component or sends a request. |
| R × C | A definitive container reads its own source from what F4 returned. Under a probe the item whose F4 is left out is never a source (§4.4). |
| R × D | The baseline read at measuring equals F4's only if both have the same definiteness: one function builds both inputs. |
| P × F | A synthesized value is an edge of an item at its computed position. |
| P × C | Leaving F4 out loses no position, since none is read from it. |
| A × F | The per-line function is given the container's context, which holds the physical main axis and the writing mode. |
| A × V | Without the axis there is no shared baseline at all, which differs from one of 0. |
| F × G | The per-line function forms the groups. Alignment looks up the item's, `shared_baseline` the container's; neither compares writing modes itself. |
| F × V | The shared baseline is an `Option`; no caller compares it with 0. |
| G × A | A group of vertical items compares horizontal baselines, as every group does. A number of the other axis stays inside its group: it moves no item of another one. |
| G × V | An item of the round with `read_at_measuring` always finds its group, also at 0 or below. A collapsed item is no item of the last round and may find none (§4.4). |
| G × C | Every item with a record has a group, so a first line with such an item has a shared baseline, whatever its direction (§4.4). |
| F × C | Which items get the request is `read_at_measuring` with a stated cross size. The request is recorded on the item, and F4 is left out by that record, not by a second condition. |
| C × D | The request is the placing input, definiteness included, so there is nothing F4 would add. |
| R × G, R × V, P × A, P × G, P × V, P × D, G × D, A × C, A × D, F × D, V × C, V × D | None. |

FB-B is on none of these axes: it changes how high a line of columns is, and no baseline and no origin of a height.

## §3. Spec coverage map

Section numbers and titles from `.claude/tools/webref coverage-map`, prose from `.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS FLEXBOX 1 §8.3 Cross-axis Alignment: the align-items and align-self properties | `baseline`: "the item with the largest distance between its baseline and its cross-start margin edge is placed flush against the cross-start edge of the line. If the item does not have a baseline in the necessary axis, then one is synthesized from the flex item’s border box" | horizontal main axis: built. Vertical: no answer has that axis (A) | `read_at_measuring` (NEW), `line_baselines` (NEW), `cross_align_offset` | ✗ (vertical main axis: the axis slot; `wrap-reverse`: `#11-row-flex-wrap-reverse-cross-start-alignment`) | yes |
| CSS FLEXBOX 1 §9.6 Cross-Axis Alignment | step 2: "Align all flex items along the cross-axis per align-self, if neither of the item’s cross-axis margins are auto" | an item with an auto cross margin does not participate | `read_at_measuring` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | step 2.1: "Collect all the flex items whose inline-axis is parallel to the main-axis, whose align-self is baseline, and whose cross-axis margins are both non-auto", then "sum these two values"; step 2.3: "the largest of the numbers found in the previous two steps and zero" | the two distances are signed; zero enters at step 2.3 only | `line_baselines` | ✗ (vertical main axis: the axis slot; step 4 is built before FB-1, in rounds.rs) | yes |
| CSS FLEXBOX 1 §8.5 Flex Container Baselines | main-axis set, steps 1 to 5; cross-axis set, steps 1, 2 | horizontal writing mode: a row has the main-axis set, a column the cross-axis set. Vertical writing mode: the set is vertical (A) | `shared_baseline` (NEW), `sources` (NEW) | ✗ (main-axis step 2: an item with several lines answers its first one, the slot for last baselines, §8; vertical container: the axis slot) | yes |
| CSS FLEXBOX 1 §9.8 Definite and Indefinite Sizes | item 1: "If the flex container has a definite main size, then the post-flexing main sizes of its flex items are treated as definite"; item 2: "If a flex item’s flex basis is definite, then its post-flexing main size is also definite" | vertical main axis: built here. Horizontal: definite, as today | `main_is_definite` (NEW), `placing_input` (NEW), `layout_items_cross` | ✗ (cross sizes: `#11-flex-item-percentage-after-cross-size`) | yes |
| CSS SIZING 3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes | "a flex-basis in flex layout) that causes it to depend on the size of its contents, the box’s percentage is not resolved and instead behaves as auto" | for a height that is the item's block size. Else "the percentage is resolved against the containing block’s size" | `main_is_definite` | ✓ | yes |
| CSS ALIGN 3 §9.2 Baseline Alignment Grouping | compatible: "the same block flow direction and same baseline alignment preference", or "opposite block flow direction and opposite baseline alignment preference" | the first. The second needs groups of last baselines, which are not built | `baseline_compatible` (NEW), `line_baselines` | ✗ (the second: `#11-last-baseline-alignment-missing`) | yes |
| CSS ALIGN 3 §9.3 Aligning Boxes by Baseline | step 3: "Position the aligned baseline-sharing group within the alignment container according to its fallback alignment" | each group from the edge of the line from which main measures | `cross_align_offset` | ✗ (§9) | yes |
| CSS ALIGN 3 §9.1 Determining the Baselines of a Box | "Each box, for a given axis, has potentially a first baseline set"; "synthesize the alphabetic baseline from the line-under line" | an item's answer is its formatter's; synthesis is from the bottom border edge | `FlexItem::baseline_or_synthesized` | ✗ (the clamp of a scroll container: its slot, §8) | yes |
| CSS GRID 2 §7.2.1 Track Sizes | a percentage row "must be treated as auto, for the purpose of calculating the intrinsic sizes of the grid container and then resolve against that resulting grid container size for the purpose of laying out the grid and its items" | the second half | `percentage_tracks_to_auto`, `resolve_tracks` | ✓ (an `auto` height that nobody assigned too: §4.2) | yes |
| CSS GRID 2 §7.2.3.2 Repeat-to-fill: auto-fill and auto-fit repetitions | the number of repetitions | all four forms, §7.1 | `compute_auto_repeat_count` | ✓ | yes |
| CSS GRID 2 §11.5 Aligning the Grid: the justify-content and align-content properties | "the grid tracks are aligned within the content box" | rows | `distribute_tracks` | ✓ | yes |
| CSS GRID 2 §12.2 Track Sizing Terminology | "If the grid container’s size is definite, then use the size of its content box." | silent on a height that is known and not definite: §4.2 | `resolve_tracks` | ✓ | yes |
| CSS GRID 2 §12.7 Expand Flexible Tracks | "treating the free space as definite and the available grid space as equal to the grid container’s inner size when it’s sized to its min-width/height (max-width/height)" | the grid's own limit: built by the grid-limits PR. A height that the parent set: §4.2 | `resolve_tracks` | ✓ | yes |
| CSS GAPS 1 §2.3 Percentages In gap Properties | grid: "resolve against the box’s content box when laying out the box’s contents"; flex: "Cyclic percentage sizes resolve against zero in all cases." | `row-gap` | `resolve_gap` in the grid's lib.rs; the flex crate's as it is | ✓ | yes |
| CSS MULTICOL 1 §2 The Multi-Column Model | "the height of each column will be equivalent to the used height of the multi-column container’s content box"; "the columns before the spanning element are balanced and shortened to fit their content. Content after the spanning element then flows into a new, subsequent line of column boxes" | every origin of the height | `layout_multicol` | ✓ | yes |
| CSS MULTICOL 1 §6.1 Spanning An Element Across Columns: the column-span property | content before a spanner "is automatically balanced across all columns in the immediately preceding multi-column line" | every height | `layout_multicol`, `layout_normal_segment` | ✓ | yes |
| CSS MULTICOL 1 §7 Filling Columns | "user agents should try to minimize variations in column height, while honoring forced breaks, widows and orphans, and other properties that may affect column heights" | no algorithm is given: the search stays, its result becomes the height of the content | `fill_columns_balanced` | ✗ (more columns than `column-count`, a child of another formatter that is broken: §4.2) | yes |
| CSS BREAK 3 §5.2 Adjoining Margins at Breaks | "When an unforced break occurs before or after a block-level box, any margins adjoining the break are truncated to zero" | not built, as today: the margin counts in the fit and in the height | `stack_block_children` | ✗ (`#11-placed-before-a-break-keeps-its-margin`) | yes |
| CSS MULTICOL 1 §7.1 Column Balancing: the column-fill property | the property is for "content in a multi-column line that does not immediately precede a spanner" | the last segment | `layout_normal_segment` | ✓ | yes |
| CSS MULTICOL 1 §8.2 Pagination and Overflow Outside Multicol Containers | with a constrained height "additional column boxes are created in the inline direction" | the height left after a spanner | `fill_columns_sequential`, as it is | ✓ | yes |
| CSS TABLES 3 §3.10.2 Row layout (first pass) | "cell heights are considered auto"; percentage children of a cell are `auto`, "and a 0px height if they have not" one of the named `overflow` values | cells with a percentage height in a table of known height | `layout_table`, the block formatter's input for a child | ✗ (other cells: `#11-table-first-pass-percentage-height-basis`) | yes |
| CSS TABLES 3 §3.10.1 Computing the table height | the minimum height of a row is the maximum of, among others, "the computed height (if definite, percentages being considered 0px) of its corresponding table-row (if any)" | tables with and without a known height | `layout_table` | ✗ (a table without a cell: `#11-table-without-cells-ignores-row-height`) | yes |
| CSS TABLES 3 §3.10.5 Distribution algorithm | "the final height assigned to each row will be the weighted mean of the base and the reference size that yields the correct total height"; else the rest goes to the "auto-height" rows, or to all | every known height | `layout_table`, `redistribute_surplus` goes | ✓ | yes |

**Breadth**: K=8 specs, M=24 entries (verified 2026-12-24 by `.claude/tools/webref coverage-map`). **Split decision**:
split, as §7 does, into nine PRs with one question each. None touches more than two of these specifications but FB-2,
whose question is one and whose places are four formatters.

### §3.1 User-input touch audit

Page CSS reaches every branch; no new input does. The cost of nesting: §4.4. `MAX_LAYOUT_DEPTH` is unchanged.

## §4. Design

### §4.1 The specification: two axes, three sets of items

Alignment compares baselines parallel to the **main axis**. The container's own set is parallel to its **inline axis**
(§8.5): the main-axis set where that is the main axis, the cross-axis set where it is the cross axis, as in a column.

| An item | Where | Condition | Used for |
|---|---|---|---|
| **participates** | §8.3; §9.6 step 2 | `align-self: baseline`, no auto cross margin | its position on the line; the shared baseline of its **group**, the largest distance of §8.3 among the group's items |
| is **collected** | §9.4 step 2.1 | it participates, and its inline axis is parallel to the main axis | the cross size of its line |
| is a **source** | §8.5 | main-axis set: only if no item of the startmost line participates; then "the first such flex item in order-modified document order" that has a baseline set, else the startmost item, synthesized. Cross-axis set: "the startmost/endmost flex item", whatever its alignment | the container's own baseline |

**Groups** (PM 3020; basis: the specification). Flexbox §8.3 aligns "all participating flex items on the line". Align
§1.1 says "The property definitions here supersede those in [CSS-FLEXBOX-1]", Flexbox §1.2 agrees, and Align §9.2 lets
two boxes share a baseline only under the condition quoted in §3. With first baselines only, that is the same block flow
direction, not horizontal against vertical: `vertical-rl` and `vertical-lr` are two groups, `vertical-rl` and
`sideways-rl` one. So the items collected by §9.4 are the horizontal group. Items of another group count for the line by
their outer size only, and may overflow it (row 31).

"Startmost" is read by Flexbox §2, where lines and items are placed "starting on the cross-start side" and "starting on
the main-start side": the first line, and the first item in `order`, also in `row-reverse`, `column-reverse` and
`wrap-reverse`, where they are drawn at the other end. The code does the same.

### §4.2 Two questions about a height

**1. May a percentage resolve against it?** `main_is_definite(item, ctx)` (NEW, FB-3) is called by F3 and by
`placing_input`. Today F4 says that the height of every column item is definite, and F3 says it by default (read). On a
vertical main axis it holds if

1. the container's main size is definite (`ctx.main_reference` is `Some`): §9.8 item 1; or
2. the item's flex basis is definite (`resolve_flex_basis` returned a size): §9.8 item 2; or
3. the item is in a vertical writing mode: its height is its inline size, and Sizing §5.2.1 excludes only "a block-axis
   size" from resolving. Without this a page that is right on main would break.

On a horizontal main axis it holds always, as today. A note in Sizing §5.2.1 says that "children of flex items in both
axes do allow percentages to resolve"; it is not normative, and an `auto` column with a content basis is no case of
§9.8.

**2. Is the height known?** Formatters ask this too, to align rows or to fill columns. With question 1 alone, the places
marked below would lose a height they have on main, and rows 34 to 42 of §5 would break. So the readers come first
(FB-2, and FB-2t for the table; FB-M clears the way for the columns). The assignment says where a size comes from; the
enum replaces `definite_for_percentages: Size<bool>`:

```rust
/// Where an assigned size comes from.                                              // (NEW), elidex-layout-block, lib.rs
pub enum SizeOrigin {
    /// Percentages of the children resolve against it.
    Definite,
    /// The parent's algorithm set it: the main size of a column's item after flexing, or a height raised or cut by a
    /// limit of an absolutely positioned box. Known, but no reference for percentages.
    Set,
    /// The content's own size, handed back: a row item that is not stretched, an absolutely positioned box.
    Content,
}
```

`AssignedAxis` gets `known` (NEW), the used size unless it is `Content`; `reference` stays what `Definite` gives.
**Why three.** A `Content` size was worked out without a height. To lay the same content out with it can only change the
result: the vertical box of row 44 would grow and no longer fit. That is the defect of
`#11-orthogonal-flow-indefinite-available-space`, which the block formatter has for its block children today; this unit
does not spread it. From FB-2 to FB-3 the main size of a column's item stays `Definite`, so no such page moves in FB-2.

**The grid is simpler.** Percentage rows, `row-gap`, free space and `align-content` take the used height of either
origin (§7.2.1, Gaps §2.3, §11.5, quoted in §3); a percentage row becomes `auto` only while no height is known. Only the
number of repetitions keeps the definite height, until AR (§7.1). For `fr` rows css-grid-2 §12.7 says so itself where
the height is the grid's own minimum or maximum (quoted in §3), and the grid-limits PR builds that, with
`align-content`. For a height set by flex beyond the grid's own limits, and for `auto` rows, §12.2 and §12.7 have no
line, and elidex decides it the same way: such a height does not come from the grid's content, so the content-based
case, treated like max-content, does not apply either. The code comment says the same. A grid with a `Content` height
has no known height for its `fr` rows: they follow the indefinite case of §12.7, which the flexible-rows PR builds.
**On main since #1303** (read at a132c6239): `layout_grid` sizes the rows, their gap and `align-content` in
`content_block`, the height of the content box, whatever its origin. With #1307 the height that comes from the rows is
found first, and the rows are then sized in it, `fr` rows too. So nothing is left at place 3, and at place 4 only the
percentage rows (`final_defs`), and whether the minimum of an item counts as that of a grid sized by its rows
(`set_row_minimums`). The percentage rows go further than the sentence above: docs/plans/2026-12-grid-block-size.md
(§4.6 there) leaves to FB-2 that they are `auto` only while the size of the grid is found, and resolve against that size
in every grid, as §7.2.1 has it. That includes a grid whose `auto` height nobody assigned. `set_row_minimums` stays as
it is: with a `Set` height counted as known there, a flexible row in a box cut by `max-height` would lose the automatic
minimum of its item (rows 80, 20 would go to 50, 50), as it does today in a definite height
(`#11-grid-track-ignores-minimum-contribution`).

**As built in FB-2.** An absolutely positioned box is measured without its own limits on the block axis
(`limits_by_parent`), and they are applied to the result: only so can it be said whether a limit changed the size
(`Set`) or not (`Content`). At place 8 `stack_block_children` takes the known size beside its input, whose height can be
a `Content` one (place 12). Place 5 is not changed: the only `Set` height of FB-2, that of an absolutely positioned
box, is also in its `containing`, which `measure_item_content` reads. A percentage inside `minmax()`,
except as the maximum beside an `auto` minimum, is still 0 while the size of the grid is found; G4 of the grid plan
makes it `auto`.

**As built in FB-3.** `main_origin` turns the answer of `main_is_definite` into `Definite` or `Set`, for places 1, 2 and
15. In row 39 the 300 now reach the grid as `available_height_if_indefinite`, not as `containing.height`, and place 5
passes them on to its probes there, so that they are no reference. Place 12 puts a `Content` height in the same field.
So the field says where its height comes from, `Set` or `Content`, and place 5 takes a `Set` one only: a grid that is a
block child of M keeps its columns, and one in a centre row too. A grid in P gets the height for its probes as well. In a
grid that is M, a flexible row is no longer below the minimum of its item (`set_row_minimums`, as in P).

**The readers.** The search, over the production files of the six layout crates at 505c27e59: `git grep -n -P
'definite_for_percentages|reference_or_else|available_height|basis\.size|\.basis\b|basis\.block\(|basis\.inline\(|
containing\.height|containing\.block|resolved_height|block_available|\.reference\b|content\.height|used_block'`, one
line, 132 hits with definitions and constructors. "%" asks question 1, "height" question 2. **Bold**: asks the wrong
one.

| # | Crate, function | Uses the value for | Question | PR |
|---|---|---|---|---|
| **1** | flex, `layout_items_cross` | the space of an item (F3) | **height, reads %**: pass `known` as `available_height_if_indefinite` | FB-2 |
| **2** | flex, `placing_input` | the same (F4) | **the same** | FB-2 |
| 3 | grid, `distribute_tracks` in `layout_grid` | `align-content` | height, since #1303 | — |
| **4** | grid, `resolve_tracks`, `percentage_tracks_to_auto`, `resolve_gap` for rows | free space, `row-gap`: height, since #1303. Percentage rows | **height, reads %** | FB-2 |
| **5** | grid, `measure_item_content` | the space of an item while columns are measured | **height, reads %** | FB-3 |
| **6** | multicol, `layout_multicol`: `definite_height` | the height columns are filled to | **height, reads %** | FB-2 |
| **7** | multicol, the spanner's input | the space of the spanner | **height, reads %** | FB-2 |
| **8** | block, `layout_block_inner` and children/helpers.rs → `layout_inline_context_fragmented` → inline/atomic.rs | the space of an atomic inline | **height, reads %**: one more argument beside `containing_block_size` | FB-2 |
| **9** | table, `layout_table`: `table_explicit_height` | percentage heights of cells; the space of a vertical cell | **height, reads %** (below) | FB-2t |
| 10 | grid, `expand_with_names`, `collapsed_auto_fit_tracks`, in `layout_grid` and in `compute_grid_intrinsic` | the number of repetitions | %, or else the grid's own limits; the two functions get the same value | AR |
| 11 | block, `layout_block_inner`: `child_phys_height`, limits, relative offsets | percentages of children | % | — |
| 12 | block, the input of `stack_block_children`; floats | the space of a child | height, `Content` too: the slot named above | — |
| 13 | block, `available_height()`, `used_inline_size` | the space of the box itself | height | — |
| 14 | block, positioned/layout.rs | assigns | says the origin | FB-2 |
| 15 | flex, `relayout_item_at_position` | assigns | says the origin: main size by question 1, cross size `Definite` if stretched or stated, else `Content` | FB-2, FB-3 |
| 16 | flex, `used_height`, `height_sizing`, `needs_content_height` | its own box, the main size | height | — |
| 17 | flex, `main_reference`, `item_basis`, `resolve_flex_basis`, `preferred_cross`, both gaps | percentages | % (gaps: Gaps §2.3, zero) | — |
| 18 | grid, `used_block`, `block_extent` | its own box | height | — |
| 19 | multicol, `final_block`; column inputs | its own box; a column always has a height | height | — |
| 20 | table, `used_height` | sharing out what is left; its own box | height | — |
| 21 | elidex-layout, `shrink_to_fit_input` | the space of a fitted box | height | — |

**FB-B, the height of a balanced column.** `fill_columns_balanced` (fill.rs) stops its search when the bounds are less
than 1px apart, or after ten steps, and returns the upper bound `high`. So columns of 100 are 100.78 high, and columns
of 2000 are 2001.95. The specification has them "shortened to fit their content" (§2). The search and the definitive
pass stay, and no pass is added:

- **The height.** After the definitive pass at `high`: if there are at most `count` columns, none overflows, and the
  tallest content is known and smaller than `high`, the height is that of the tallest content. Otherwise it is `high`,
  as today.
- **The content of a column** is `ColumnFragment::extent: Option<f32>` (NEW). `StackResult::height` cannot be used: it
  leaves out the child that a break is in. `stack_block_children` returns `extent` (NEW), the largest value of its
  cursor after a child or a run of lines that stays in this column, and the bottom of the floats that stay. A child that
  is broken adds where it ends itself: `LayoutOutcome::extent` (NEW), from block layout, with its margin, border and
  padding at the start; a margin that collapsed through that start counts once.
- **Not known**: `None` for a flex, grid or table container that is broken. Its token leaves out its own padding, and
  counts the columns before (read). Such a line of columns keeps `high` until
  `#11-resumed-flex-grid-table-one-row-per-fragment` and `#11-flex-column-break-leaves-out-padding` are closed. The same
  containers unbroken are boxes like any other.
- **Why the same columns come out at the smaller height**: every child that stays was compared with `extent` or less,
  and the break that was best among those that fit is still among them and still the best.
- **This matters, because the height comes back.** A grid that stretches the item, a column's item or a table cell is
  given the measured height and fills its columns again, up to it. Today the part of a pixel too much hides the rounding
  of f32 on that way: in row 81, 100 + 28.4 − 28.4 is 99.99999, and the exact height alone would give three columns, 80,
  80, 40, where main has two. So a column takes content that is larger than it by up to `FIT_SLACK` (NEW), 1/64 px. It
  is added in one place, where `fill_columns_sequential` makes the `FragmentainerContext`; percentages and the
  containing block keep the height without it. All columns get it, those of a stated height too.
- **Edges of a broken box** are counted as layout places them today, so that a refill gives the same columns. With
  `box-decoration-break: clone` its padding and border at the end count, since the fit subtracts them. A box that
  continues from the column before and breaks again counts its margin, border and padding at the start again. For
  `slice` that place is wrong (`#11-continued-box-repeats-its-start-edge`, §8).
- **Margins at the end of a column** count, as they do in the fit today: the margin after the last child, also before a
  break. By CSS Break 3 §5.2 the margins at an unforced break are zero. The height alone cannot follow that: laid out
  again at a height without the margin, the last child would go to the next column. The slot is
  `#11-placed-before-a-break-keeps-its-margin`.
- **A child that a break is in, below other content or with a margin at its start**, is given the whole height of the
  column, not what is left (`#11-in-flow-child-fragmentainer-ignores-position`), so it can stand out of the column. Its
  `extent` is then larger than `high`, and `high` stays. Page: a 16px block and a block with 20 lines of 16px in two
  columns: 176 in a column of 168.66, as on main.
- **Forced breaks.** Where they make no more than `count` columns, the rule holds. Where they make more, no height
  passes the search, and `high` stays the height of the whole content
  (`#11-multicol-forced-breaks-make-columns-too-high`, §8).
- **Monolithic content** is a child that does not break: its margin box counts. A **nested multicol container** is one
  too, since `layout_multicol` returns no token; its height is exact by the same rule.
- **Floats** count by the bottom of their margin box, in every column they are in. **Absolutely positioned boxes** do
  not count, as in the search today. A column with only such boxes has an `extent` of 0.
- **`max_height` reached**: there are more columns than `count`, or one overflows, so the height is the maximum. If the
  content fits below the maximum, the rule holds.
- **Content without height**: `high` is 0, and stays.
- **Who reads the height**: `layout_multicol` for the place of the next segment or spanner and for the height of the
  container, and the segments of `MulticolInfo`, from which the column rules get their length. All of them get the smaller
  number. A percentage height in a column was resolved against `high` and keeps the size it has on main; css-multicol-1
  does not say what it resolves against while the container has no height.

**FB-M, the columns around a spanner.** One rule for every height and every `column-fill`. Today each segment gets the
whole height, and `column-fill: auto` fills a segment before a spanner one column after the other (read).

- A segment before a spanner is balanced (§6.1). Only the last one follows `column-fill` (§7.1).
- **What is left**: the height of a segment is the container's height, or its maximum if it has none, minus what the
  segments and spanners before it took. It is the limit for balancing, `balance_max_height` included, and the height to
  fill for `column-fill: auto`. This holds for a definite height too: with the whole height again, the columns below a
  spanner leave the container. Content that does not fit goes to more columns beside them (§8.2).
- **As built** (#1359): the container's height is its used height and is not cut by `max-height` again. A `min-height`
  above the maximum wins (CSS 2 §10.7), also where the height is `auto`; so does a height that a parent gives without
  asking for the limits, as the column of a vertical table gives it to a horizontal cell.
- If nothing is left, the segment is balanced without a limit, as in a container without a height. The specification is
  silent on a line of columns without room; basis: design, no content in columns of no height.

**FB-2t, the table.** How high are the rows? One rule for every table: §3.10.1 for the base sizes, and where the height
is known, stated or `Set`, §3.10.5 for the rest.

- **Base size**: a row from its cells as measured, a cell with a percentage height measured at `auto`, and not less than
  the length stated on the row itself, in tables with and without a known height. A percentage on the row counts as 0.
- **Reference size**: the same rows with each such cell, and each row with a percentage, raised to its percentage of the
  table's height, in arithmetic. In a table without a known height such a percentage has no effect, as today.
- **Row spans** come after this, for both sizes: §3.10.2 starts them from "the height specified on the corresponding
  table-row (if any)", among others. What a spanning cell lacks is shared as today.
- **The height of a row is that of its track.** Padding does not apply to a row (CSS 2 §8.4), so `box-sizing` makes no
  difference; `border-spacing` lies outside. In a table in a vertical writing mode it is the `width` of the row.
- **A row group**: a length is ignored (§3.10.2). A percentage enters the reference sizes by §3.10.5; no section says
  how it is divided among the rows of the group. elidex decides it: the group counts like a cell that spans its rows and
  is as high as the percentage, so the step for row spans does it, and what is lacking goes to its rows in equal parts.
- **An "auto-height" row** is one without a stated length or percentage, on itself and on every cell that spans only it,
  and without a percentage on its row group.
- **Final size**: the base sizes if they alone exceed the table; the weighted mean if the reference sizes do; else the
  rest goes in equal parts to the rows that no stated height sizes, or to all if there is none. `redistribute_surplus`,
  which shares by size, goes. It cannot stay: with it row 63 would go from 150, 150 to 265, 35 in P.
- **Space of a vertical cell**: the smaller of the known height and the cell's width, which is what it gets without a
  height. No such cell grows.

**The first pass can be separated only in part.** Measuring a cell of `height: 50%` at `auto` needs the rule for its
percentage children too. Page, row 62: a cell with `height: 100%` holds a block with `height: 100%; overflow: auto` and
500px of content. Main gives the block 300 of a 300px table; at `auto` it would be 500 high, and so would the row. So
FB-2t builds §3.10.2 for the cells with a percentage height in a table of known height: a percentage child is `auto`,
and 0 high if it is a scroll container and not replaced. The block formatter does it in one place, by assigning 0 to the
child under a new `ItemContext::TableCellMeasure` (NEW). All other cells keep today's way without a page moving: a cell
with `height: auto` or a length, and tables without a known height. They stay with the slot (§8). **Why not a table
without a known height**: its rows come from the content alone, so the 0px rule would take the 500px of such a block
away from the row, and nothing would give them back: the row would go from 500 to 0. That needs the rule of §3.10.6 for
the second pass first, so it is left to the slot on purpose.

**As built in FB-2t.** The 0px rule is one function, `size_child_of_measured_cell`, asked on every way to a child of the
cell: blocks, floats, atomic inlines, columns and spanners. A child that is a table is `auto` (§3.6.1). Percentages in
the columns of a measured cell are `auto` too. A `calc()` with a percentage and a length counts as `auto` on a cell, a
row and a row group (CSS Values 4 §10.11). A percentage on a cell that spans several rows raises their reference sizes
and leaves them "auto-height". The alignment of baselines counts in the base sizes only.
The table's own `height` is that of the rows and the spacing, and the captions are beside it (CSS 2 §17.4); a height that
the parent gives includes them, so there the rows share it without the caption above. The caption below is not left out of
that one, as before. A row with `visibility: collapse` keeps its base size: its own `height` is not read and it has no part
in the rest. The space of its content stays (`#11-table-visibility-collapse-tracks`).

### §4.3 The per-line function and the three functions

In baseline.rs, but for `baseline_compatible`, which is in the block crate's helpers.rs, where grid can call it. Grid is
its next user (§8); this unit does not apply it there. None sends a request or reads a component. K2's draft calls
`read_at_measuring` `read_for_size`; it takes this name at its fit check.

```rust
/// Whether two boxes with first-baseline preference can share a baseline (CSS Align 3 §9.2): the same block flow
/// direction. A last-baseline preference will need the preferences as arguments, for the opposite pair.
pub fn baseline_compatible(a: WritingMode, b: WritingMode) -> bool;                                        // (NEW)

/// Whether the container reads this item's baseline at measuring: it participates, and the main axis is horizontal.
pub(crate) fn read_at_measuring(item: &FlexItem, ctx: &FlexContext) -> bool;                               // (NEW)

/// One line, from its items' answers and cross sizes.
pub(crate) fn line_baselines(line: &[FlexItem], ctx: &FlexContext) -> LineBaselines;                       // (NEW)
pub(crate) struct LineBaselines {                                                                          // (NEW)
    /// The groups, by their first participating item: its writing mode, and the largest distance of an item's
    /// baseline below its top margin edge. Empty: no item participates.
    pub groups: Vec<(WritingMode, f32)>,
    /// The size of the line by §9.4 steps 2.1 to 2.3.
    pub cross_size: f32,
}

/// The shared baseline the container takes from the startmost line, from the top of the container's content box.
pub(crate) fn shared_baseline(items: &[FlexItem], lines: &LineGeometry, ctx: &FlexContext) -> Option<f32>;      // (NEW)

/// The items the container's baseline can come from, in the order to ask, and the value if none has one.
pub(crate) fn sources(items: &[FlexItem], lines: &LineGeometry, ctx: &FlexContext) -> Sources;             // (NEW)
pub(crate) struct Sources { pub order: Vec<usize>, pub synthesized: Option<f32> }                          // (NEW)
```

It comes in two steps. FB-4 brings `line_baselines` with `shared: Option<f32>` in place of `groups`, over the items that
main counts, and `shared_baseline`; FB-5 brings the groups and the other functions.
**As built in FB-4**: since #1324 `line_metrics` (algo.rs) is this function with one shared baseline, and `layout_lines`
already keeps it for both uses. So FB-4 only gives its distances their signs. FB-5 replaces it with the groups.

**As built in FB-5**: `shared_baseline` takes no items, since the line ranges say which line has one. `sources` takes the
placements of `item_placements` too, so that they are computed once. `container_baseline` puts the two together with the
outcomes of `place_items`, and `answered_baseline` adds the returned edges. A group is kept with its distance from the
cross-start edge of the line, as `line_metrics` had it since #1324, and `layout_lines` turns it into one from the top.
Two rules came with the review of this code, since the baselines of steps 3 and 4 would else make a page worse than main
has it. (1) Main-axis step 2: if no item of the first line is aligned by its first baseline, those aligned by their last
one are the only `sources`. They stand at the end of the line since #1324. (2) `layout_flex` returns no baseline outside
the border edges of a scroll container (CSS Align 3 §9.1).

`line_baselines` runs once per line and round, in `layout_lines` (rounds.rs). An item's distance is
`baseline_or_synthesized`: its top margin, the returned top border and padding, and its answer; or its bottom border
edge. The collected items are those with `read_at_measuring` in a horizontal writing mode; `cross_size` is the largest
distance above plus the largest below, both signed, or the largest outer cross size of the others, or zero, whichever is
largest. `layout_lines` then raises the size of a line to that of its largest strut, as it does today. The result is
kept in `LineGeometry`, and the three uses are:

| Use | What it takes | Its own condition |
|---|---|---|
| line sizes, `compute_line_cross_sizes` | `cross_size` of each line | none |
| alignment, `cross_align_offset` | the shared baseline of the item's group minus the item's distance, for an item with `read_at_measuring`. Never negative, since the shared one is the largest (collapsed items: §4.4). Any other item takes the arms of today | none besides `read_at_measuring` |
| `shared_baseline` | that of one group of the first line (below) plus the line's placed offset, where the container has the main-axis set | the container's axis only (below) |

**The container's own baseline with two groups** is that of the group compatible with the container's writing mode, else
that of the first group, the one of the first participating item. The specification is silent: §8.5 step 1 speaks of one
"shared alignment baseline". Basis: design. The answer is read as a baseline of the container's own direction, so the
items of that direction give it; without one, order decides, as in §8.5 step 3.

The placed offset of a line is the one `item_placements` uses: with `wrap-reverse` measured from the other edge. So a
second line, and a line on a horizontal main axis in a vertical writing mode, follow the rule of the first. A container
without items has neither a shared baseline nor sources (§8.5, main-axis step 5, cross-axis step 2).

| Container | `shared_baseline` | `sources` |
|---|---|---|
| horizontal writing mode, row | that of the first line, if an item participates | the items of the first line in order; synthesized: the bottom border edge of the first |
| horizontal writing mode, column | `None` | the first item alone; synthesized: its bottom border edge |
| vertical writing mode | `None` | none, and no synthesized value: the container answers "none" (§8.5 and A) |

`sources` gets the edge from `item_placements`. **Collapsed items** are not in the second round (`take_collapsed`,
rounds.rs), so they are on no line, in no group and no source (row 24). A line can then hold struts only. "The first
line" here is the first one that has an item; the specification is silent on this, and main's fallback, the first item
that is left, does the same. If all items are collapsed, the container answers as one without items.

### §4.4 The requests, and the rule for a chain

`position_items` becomes two steps. `item_placements` (NEW) returns position, used margins and size of every item: the
arithmetic of today's loop, with #1217's negative free space. `place_items` (NEW) sends F4 for each and returns the
outcomes. Both take the input from `placing_input` (NEW).

- **Read at measuring.** `layout_items_cross` keeps the answer of F3 for an item with `read_at_measuring`. If such an
  item has a stated cross size there is no F3, and it gets one request instead: its `placing_input` with `is_probe` set,
  at offset 0, before auto margins are distributed. This is recorded on the item. Its cross size does not change after
  that, since such an item does not stretch; a debug assertion after `stretch_items` says so. An item that is alone in
  its group stands at the edge whatever its number is. It is asked all the same: the number is the container's own
  baseline where its group is the one taken, and is compared where a second item of its direction is on the line. To
  leave the request out, `read_at_measuring` would have to know the line; the rule below bounds its cost.
- **The container's own baseline.** `shared_baseline` if it is `Some`; else the first of `sources` whose F4 returned a
  baseline, plus its placement; else the synthesized value. Probe and definitive layout do the same until K2 (flex).
- **The second round.** If an item is collapsed, `layout_lines` runs twice, and the line size of the first round needs
  the baselines too. The record holds the main size the item was asked with. The second round asks again only if the
  main size has changed, since the request is otherwise the same (invariant C). F3 is sent again there, as today.
- **Placing a collapsed item.** `place_collapsed` places the collapsed items, each alone on a line that has the size of
  its strut's line. As built (since #1324): a collapsed item is in no group, so it stands at the edge of the line. Nobody
  reads its outcome.
- **The rule.** `place_items` leaves an item's F4 out exactly when the container's own layout is a probe **and** the
  item has that record. A definitive layout sends every F4. This holds for a collapsed item too: its main size is 0 by
  then, but nothing reads that F4 under a probe.

**Nothing reads what it would have placed** (read, `layout_flex` after the placing step). The fragmentation functions
read styles, final sizes and line sizes; `collect_abspos_static_positions` reads the container's origin and styles;
positioned boxes are laid out only in a definitive layout; the content size comes from the lines. The container's own
baseline does not read it either: an item with the record participates on a horizontal main axis, so on the first line
of a container with the main-axis set it is in a group, `shared_baseline` is `Some` and `sources` is not asked; on a
later line it is no source; a container in a vertical writing mode has no sources; and in a column of a horizontal
writing mode no item has the record. The boxes below the item stay at offset 0 until the definitive layout that follows
places them.

**The count** of layouts of the innermost of k nested items, each a baseline row (derived; m is the number of F1 and F2
requests the item needs). With the rule the innermost box has p(k) = (m + 1)·(p(k−1) + 1) probes, p(0) = 0, and one
definitive layout:

| Items | Main, depth 1, 4, 8 | FB-5, without the rule | FB-5 |
|---|---|---|---|
| height and flex basis stated: m = 0 | 1, 1, 1 | 2, 16, 256 | **2, 5, 9**: k + 1 |
| height stated, `width: auto`: m = 1, until PR 5 removes F1 | 2, 16, 256 | 3, 81, 6561 | **3, 31, 511**: under twice main |
| height `auto`, `width: auto`: F3 and F4 differ | 3, 81, 6561 | the same | the same; K2 (flex) |
| centre rows with height and flex basis stated: no item is read at measuring | 1, 1, 1 | the same | the same |

**As measured at 5d24565cd**: since #1324 main sends the request for a stated cross size without the rule, so its first
row is 2, 16, 256 and its second 3, 81, 6561. The chain that alternates, below, had 2, 4, 16 and has 2, 3, 5. The first
chain with a collapsed item in each row had 3, 81, 6561 with items that shrink, and has 3, 31, 511; without flexing it
has 2, 5, 9.

The first two rows of main are measured; every other count is derived. In a chain whose rows each have a collapsed item
beside the nested one, the first row of the table stays as it is where the items do not flex. Where they do, the main
size changes between the rounds, the item is asked in both, and the count is that of the second row: 3, 31, 511.

A chain that mixes the first and the last row has 1 plus the number of baseline rows above the box. The rule agrees
with K2's §5.4 rule 1 (the same request from the same function, once) and with its §7.2 (the same list of reads). K2-3
replaces it by leaving out every F4 under a probe.

## §5. The difference, page by page

**Measured** on main 505c27e59: the numbers of main in 59 of the 81 rows, and those of §7.1. Not measured, so main's
numbers are derived: rows 49, 61 and 62 to 81, and the parts of other rows that say so. All numbers after a PR are
derived. The first commit of each PR runs its pages on the main of that day; a row that differs goes to the PM in a
list. That applies above all to rows 2, 3, 16, 21 to 23, 26, 28 to 33, 38, 39 and 50, which are measured again after
geometry PR 2 (§10). The harness does not read `column-fill` and `column-span`: its pages set them on the computed
style. Every page is a first layout. "Outer" is a baseline row 400px wide with `height: auto`; its items have `flex: 0 0
100px` and automatic minimums of zero (the initial value here, read), so F1 and F2 are not made. A vertical item has its
height from a `min-height` and a `max-height` of the same length: geometry PR 2 (PM 3036) gives an item that does not
stretch fit-content on the cross axis in every writing mode (Flexbox §9.4 step 7, "treating auto as fit-content"), and
this height is the same before and after it. y is the top of a border box and h a content height, from the outer
container's content box. A **chip** is an inline-block, 20px by 20px. "200px of content" in columns is ten blocks, 20px
each.

**Right before the PR of their test, and they stay so**

| # | Page | Rule | Main and after | PR of the test |
|---|---|---|---|---|
| 1 | outer: a column with `align-items: baseline` holding T2 and T; T | cross-axis set, step 1 | column y 0, T y 15, h 60 | FB-1 |
| 2 | outer: a `vertical-rl` item with `min-height: 40px; max-height: 40px` that holds T, no edges between; T | Align §9.1, block containers: the child's baseline | both y 0, h 40 | FB-1 |
| 3 | `display: flex; writing-mode: vertical-rl; flex-direction: column; align-items: baseline; width: 400px` with T and T2, both `horizontal-tb` | §8.3 on a horizontal main axis | y 15 and 0, h 40 | FB-1 |
| 4 | outer with `flex-wrap: wrap; width: 200px`: T, T2, T, T2 | §8.3 on each line | y 15, 0, 55, 40, h 80 | FB-1 |
| 5 | outer: `flex-direction: column-reverse` holding T and T2; T | step 1, "startmost" | column's baseline 55, T y 40, h 60 | FB-1 |
| 24 | a centre row with T2, `visibility: collapse`, then T: its own baseline | §9.4 step 4; §8.5 without the collapsed item | 25. Main before the PR of collapsed items: 30 | that PR has it (tests/flex_collapsed.rs) |
| 30 | outer: W (row 16); T | Align §9.2. On main W has a wrong number that happens to be T's; after FB-5 it has none | both y 0, h 60 | FB-1 |
| 34 | M: `display: grid; grid-template-rows: 20px; align-content: center` | Grid §11.5 | row y 140 | FB-2 |
| 35 | M: a grid, rows `20px 1fr 20px` | §4.2, elidex | middle row h 260 | FB-2 |
| 36 | M: a grid, rows `50% 20px`, a T in each | Grid §7.2.1 | first row h 150 | FB-2 |
| 37 | M: a grid, rows `20px 20px`, `row-gap: 10%` | Gaps §2.3, grid | gap 30, second row y 50 | FB-2 |
| 38 | an `auto` column; its item `display: flex; align-items: flex-start` holds a `vertical-rl` item with five chips, and a block 10px wide and 100px high | §4.2, the height is known | vertical item 20 wide, h 100: one line of five chips | FB-2 |
| 39 | M: a row, `align-items: flex-start`, holding a grid with `grid-template-columns: auto; justify-content: start` and the vertical item of row 38 | the same | vertical item 20 wide, h 100. It fills its column, so the column is 20 wide. The grid's box is 100 wide | FB-2 |
| 40 | M: `columns: 2; column-fill: auto`, 200px of content | Multicol §2 | all in column 1 | FB-2 |
| 41 | M: `columns: 2` with an empty `vertical-rl` spanner | §4.2 | spanner h 300 | FB-2 |
| 42 | M: a block with a `vertical-rl` inline-block that holds ten chips | §4.2 | one line, 20 wide, h 200 | FB-2 |
| 43 | a centre row with a grid, `grid-template-rows: repeat(auto-fill, 20px); grid-auto-rows: 50px`, two items below each other | Grid §7.2.3.2: "Otherwise, the specified track list repeats only once." | rows 20, 50 | FB-2 |
| 44 | a centre row with a block, `width: 100px`, that holds the inline-block of row 42 and below it T | `Content` is no space | inline-block 40 wide, h 100; T y 100; block h 120 | FB-2 |
| 46 | M, a table with `height: 300px`, and a centre row, each with a table, no spacing, two rows, cells `height: 75%` and `25%` with a T | Tables §3.10.5 | M and stated: rows 225, 75. Centre row: 20, 20 | FB-2t |
| 62 | `height: 300px`: a table with one cell, `height: 100%`, that holds a block with `height: 100%; overflow: auto` and 500px of content | Tables §3.10.2 | row 300 | FB-2t |
| 74 | 300: a row with `height: 100px` that holds a T; a row with a T2 | Tables §3.10.1, §3.10.5 | rows 100, 200; on main by chance, since sharing by size gives the same here | FB-2t |
| 75 | 300: a row with `height: 50%` that holds a T; a row with a T | §3.10.5: 150 by the percentage, the rest to the other row | rows 150, 150; on main by chance | FB-2t |

The grid of row 39 is 100 wide because `collect_flex_items` measures an item with `width: auto` by a probe at the width
of the row, and a grid fills it. PR 5 of docs/plans/2026-12-intrinsic-contribution-producer.md replaces that probe; the
column keeps its 20. The page was measured without `justify-content: start`, which main treats like the initial value.

Row 2 holds for texts of one size only: for others the two items stood on one baseline on main, and are two groups by
Align §9.2 (row 28; this corrects the second page of PM 3007). FB-5's PR text gives that reason for rows 21, 22, 28, 29,
33.

**Changed**

| # | Page | Rule | Main | After | PR | Test (NEW) |
|---|---|---|---|---|---|---|
| 45 | a centre row: `width: 100px; columns: 2; column-fill: auto`, 200px of content, a spanner 20px high, 200px of content | Multicol §2, §6.1 | columns with 100, 100 above and below; spanner y 100.78, h 221.56 | the same columns; spanner y 100, h 220 | FB-B; FB-2 keeps it | `spanner_starts_at_the_end_of_the_content` |
| 79 | a block, `columns: 2; column-rule: 1px solid`, 200px of content, no spanner | Multicol §2: "the height of each column will be equivalent to the used height of the multi-column container’s content box" | columns with 100, 100; h and rule 100.78 | h and rule 100 | FB-B | `balanced_container_is_as_high_as_its_content` |
| 80 | a block, `columns: 2`, with a block that has `padding-top: 10px` and 200px of content, then a spanner | §4.2: the broken child counts with its padding | the first column ends at 110; spanner y 110.74 | spanner y 110 | FB-B | `broken_child_counts_with_its_padding` |
| 81 | a grid, `height: auto`, with one item, `columns: 2; padding: 14.2px 0`, 200px of content | §4.2: the height comes back from the grid | columns with 100, 100; content height 100.78 | the same columns; 100, but for the rounding of f32 | FB-B | `stretched_item_keeps_its_columns` |
| 47 | P as row 34; as row 35 | Grid §11.5; §12.7: P's own minimum | row y 0; middle row h 0 | y 140; h 260 | the grid-limits PR; FB-2 keeps it | `rows_in_a_set_height` |
| 48 | P as row 36; as row 37 | Grid §7.2.1; Gaps §2.3 | first row h 20; second row y 24 | h 150; y 50 | FB-2 | `row_percentages_in_a_set_height` |
| 49 | a centre row, and a box with `position: absolute` and no limit, each a grid with rows `25% 20px` and a T in each | Grid §7.2.1: "then resolve against that resulting grid container size for the purpose of laying out the grid and its items" | first row h 20: `auto` (not measured) | h 10: 25% of 40 | FB-2 | `row_percentages_in_a_content_height` |
| 50 | P: `display: flex; align-items: flex-start` with the vertical item of row 38; P as row 42 | the height is known | h 100, as after (read: the space is the width of P); the same item with ten chips and `flex: 0 0 20px` h 100. P as row 42: h 100, 40 wide | h 100; ten chips h 200; h 200, 20 wide | FB-2 | `space_of_a_vertical_box_in_a_set_height` |
| 51 | P as row 40; and with the content of row 45 | Multicol §2, §6.1 | columns 100, 100; spanner y 100.78, below it 100, 100 | 200, 0; spanner y 100 (by FB-B), below it 180, 20 | FB-2 | `columns_fill_a_set_height` |
| 52 | P as the table of row 46 | Tables §3.10.5 | rows 150, 150 | 225, 75 | FB-2t | `cell_percentages_in_a_set_height` |
| 53 | a table with `height: 300px`, M and P, cells `75%` and `50%` with a T | the weighted mean | 225, 150, higher than the table; P: 150, 150 | 179, 121 | FB-2t | `cell_percentages_do_not_exceed_the_table` |
| 54 | the same three (measured in M): a table with an empty `vertical-rl` cell 100px wide, and a row with a T | Tables §3.10.2: "cell heights are considered auto"; §3.10.5 | rows 300, 20; P: 250, 50 | 190, 110 | FB-2t | `space_of_a_vertical_cell` |
| 63 | the same three: rows with a cell of `height: 50%` that holds a block with `height: 200%`, and a cell with a T | §3.10.2, §3.10.5: "auto-height rows receive their reference size plus some increment" | 300, 20; P: 150, 150 | 150, 150 | FB-2t | `percentage_child_does_not_size_the_row` |
| 64 | a table with `height: 300px`: a cell of `height: 50%` that holds a block with `height: 200%; overflow: auto` and 500px of content; a cell with a T | §3.10.2 | 300, 20 (measured) | 150, 150 | FB-2t | `scroll_container_in_a_percentage_cell` |
| 65 | the same three: two rows without a stated height, a T and a T2 | §3.10.5: the rest in equal parts to the rows without a stated height | rows 100, 200 | 140, 160 | FB-2t | `rest_is_shared_in_equal_parts` |
| 66 | 300: rows with a cell of `height: 100px` and a T; a T; a T2 | §3.10.5, an "auto-height" row exists: 140 left, 70 for each of the two | rows 187.5, 37.5, 75 | 100, 90, 110 | FB-2t | `rest_goes_to_auto_rows` |
| 67 | 300: two rows, cells `height: 50px` and `height: 100px`, a T in each | §3.10.5, none exists: 150 left, 75 for each | rows 100, 200 | 125, 175 | FB-2t | `rest_goes_to_all_rows` |
| 68 | 300: a cell with `rowspan="2"` and 100px of content; beside it a T, then a T2 | the span first makes the rows 40 and 60, as today; then the rest | rows 120, 180 | 140, 160 | FB-2t | `rest_after_a_row_span` |
| 69 | 300: a T; a row without a cell; a T | the empty row is sized by its content, which is none, so it is an "auto-height" row | rows 150, 0, 150 | 106.7, 86.7, 106.7 | FB-2t | `empty_row_gets_a_part` |
| 70 | 300 with `border-spacing: 10px`: a T and a T2; the same with cells `75%` and `25%` and a T in each | the spacing, 30, is no part of the rest; a percentage is of the table's height, as today | rows 90, 180; 225, 75, the table 330 high | 125, 145; 201, 69, the table 300 high | FB-2t | `spacing_is_not_shared` |
| 71 | 300: a `tbody` with `height: 200px` around a T and a T2 | §3.10.2: "heights being defined on row groups are being ignored by this algorithm" | rows 100, 200 | 140, 160, as row 65 | FB-2t | `row_group_height_is_ignored` |
| 72 | a table with `writing-mode: vertical-rl; width: 300px`, two rows whose cells hold a block 20px and 40px wide | the same on its block axis | rows 100, 200 wide | 140, 160 wide | FB-2t | `rest_in_a_vertical_table` |
| 73 | a table with `height: auto` and a row with `height: 100px` that holds a T | §3.10.1 | row 20: the height of a row is not read | 100 | FB-2t | `stated_row_height` |
| 76 | 300: a row with `height: 100px` that holds a T; a row with a T | §3.10.1, §3.10.5 | rows 150, 150 | 100, 200 | FB-2t | `stated_row_height_keeps_its_row` |
| 77 | a table with `height: auto`: a cell with `rowspan="2"` and 100px of content; beside it a T in a row with `height: 60px`, then a T | §3.10.2: the span starts from 60 and 20 and lacks 20 | rows 50, 50 | 70, 30 | FB-2t | `row_span_over_a_stated_row` |
| 78 | 300: a `tbody` with `height: 75%` around a T, then a `tbody` with a T; the same with a T and a T2 in the first | §3.10.5; §4.2, elidex: the group is raised to 225 | rows 150, 150; 75, 150, 75 | 225, 75; 102.5, 122.5, 75 | FB-2t | `row_group_percentage` |
| 55 | M: a column with `row-gap: 10%` and two T | Gaps §2.3, "In Flex Layout": "Cyclic percentage sizes resolve against zero in all cases." | gap 30, second T y 50 | gap 0, y 20 | FB-3 | `cyclic_row_gap_is_zero` |
| 56 | the content of row 45 in M; and with `height: 300px` (measured in M) | Multicol §6.1; what is left | all in column 1 above and below, spanner y 300 | columns 100, 100, spanner y 100; below it 180, 20 | FB-M | `columns_before_a_spanner_are_balanced` |
| 59 | the content of row 45 with `height: 200px` | the same; §8.2 | column 1 200 above and below, spanner y 200, end y 420 | columns 100, 100, spanner y 100; below it 80, 80, 40, the third beside the container | FB-M | `columns_below_a_spanner_get_what_is_left` |
| 60 | row 59 with `column-fill: balance`; the same with `max-height: 200px` and no height | the same | above 100, 100, spanner y 100.78; below 100, 100 | spanner y 100 (by FB-B); below 80, 80, 40 | FB-M | `balancing_is_limited_by_what_is_left` |
| 61 | row 59 with `height: 110px`: nothing is left below the spanner | §4.2, elidex | 100, 100 in columns 110 high, spanner y 110; below it 100, 100 (not measured) | spanner y 100; below it 100, 100, balanced | FB-M | `segment_without_room_is_balanced` |
| 57 | M: a grid with `repeat(auto-fill, 20px)`, four forms | Grid §7.2.3.2 | table below | table below | FB-3 | `repetitions_in_a_flexed_grid` |
| 58 | grids outside flex, §7.1 | Grid §7.2.3.2 | §7.1 | §7.1 | AR | `auto_repeat_forms` |
| 6 | an `auto` column with one `auto` item that holds T with `height: 50%` | §9.8 items 1, 2 | T h 10 | 20 | FB-3 | `percentage_in_a_content_sized_column_item` |
| 7 | outer: an item with `height: 40px` that holds T; T | the item's baseline is its text's | T y 25, h 45: no box yet, so the bottom edge | T y 0, h 40 | FB-5 | `stated_cross_size_is_asked` |
| 8 | outer: a centre row holding T with `position: relative; top: 10px`; T | the offset moves no baseline | T y 10, h 30 | T y 0, h 20 | FB-5 | `relative_offset_does_not_move_the_baseline` |
| 9 | outer: a centre row holding an empty block 30px high, then T; T | main-axis step 3 | T y 15, h 35 | T y 5, h 30 | FB-5 | `first_item_with_a_baseline_set` |
| 10 | outer: I; T. And I as a column | step 4; cross-axis step 1 | T y 25, h 45 | T y 15, h 40 | FB-5 | `synthesized_read_by_a_flex_row` |
| 11 | outer: a block that holds I and T; T | Align §9.1: the first child that contributes a set | T y 40, h 60 | T y 15, h 60 | FB-5 | `synthesized_read_by_a_block` |
| 12 | outer: a block with one line that holds I as `inline-flex`; T | the same, through the line | T y 25, h 45 | T y 15, h 40 | FB-5 | `synthesized_read_by_a_line` |
| 13 | a table row, two cells with `vertical-align: baseline`: I; T | §8.5: a flex container gives a cell a baseline "just as a line box or table-row does" | T y 25, row 45 | T y 15, row 40 | FB-5 | `synthesized_read_by_a_cell` |
| 14 | a grid, `align-items: baseline`, two 100px columns: I; T | the item's baseline | T y 25, h 40 | T y 15, h 40 | FB-5 | `synthesized_read_by_a_grid` |
| 15 | outer: a baseline row, `padding-bottom: 10px`, one empty item 0 high; T | invariant V: a shared baseline of 0 | the same: main has it right since #1324 (measured at 1b40ee02f) | row y 15, h 25 | FB-4, a control | `zero_is_a_baseline` |
| 16 | outer: a block that holds W and T; T. W is a `vertical-rl` flex row holding a `horizontal-tb` T and an empty block 40px high | §8.5: W's set is vertical, so the block's baseline is that of its T | T y 0, h 80 | T y 60, h 80 | FB-5 | `vertical_container_has_no_horizontal_baseline` |
| 17 | outer: T with `margin-top: -30px`; T with `margin-top: -20px` | §8.3: the largest distance, −5, is flush | both y −15, own baseline 0 | both y −20, own baseline −5 | FB-4 | `negative_shared_baseline` |
| 18 | outer: a block with `max-height: 10px` that holds T, alone | step 2.1: 15 + (−5) | h 15 | 10 | FB-4 | `signed_sum_short_item` |
| 19 | outer: T with `margin-bottom: -10px`, alone; and as the second line under T | the same | h 15; 35 | 10; 30 | FB-4 | `signed_sum_negative_margin` |
| 20 | outer: T with `margin-bottom: -40px`; an empty block 10px high, `align-self: flex-start` | steps 2.1 to 2.3: −20, 10, 0 | h 15 | 10 | FB-4 | `signed_sum_beside_an_uncollected_item` |
| 21 | outer: an empty `vertical-rl` item, `min-height: 100px; max-height: 100px`; T | Align §9.2: two groups; §9.4: the first is not collected | T y 85, h 105 | T y 0, h 100 | FB-5 | `orthogonal_item_is_its_own_group` |
| 22 | row 2 with `padding-left: 10px` on the block in the vertical item | two groups | T y 10, h 40 | T y 0, h 40 | FB-5 | `edge_of_another_group_moves_nothing` |
| 28 | outer: a `vertical-rl` item, `min-height: 40px; max-height: 40px`, holding T2; T | two groups | T y 15, h 40 | T y 0, h 40 | FB-5 | `horizontal_and_vertical_are_two_groups` |
| 29 | outer: the item of row 28; a `vertical-lr` item, `min-height: 20px; max-height: 20px`, holding T | two groups | y 0, 15, h 40 | y 0, 0, h 40 | FB-5 | `opposite_block_flows_are_two_groups` |
| 31 | outer: the item of row 28; a `vertical-rl` item, `min-height: 40px; max-height: 40px`, holding T | one group, still aligned; §9.4: neither is collected | y 0, 15, h 55 | y 0, 15, h 40 | FB-5 | `vertical_group_is_not_collected` |
| 33 | outer: a baseline row holding the two items of row 28; T | §4.3: the row's own baseline is its horizontal group's | row y 0, T y 15, h 40 | both y 0, h 40 | FB-5 | `own_baseline_with_two_groups` |

In rows 66 to 72 and 74 to 78, "300" is a table with `height: 300px`, without spacing unless stated.

**As measured at 5d24565cd, for FB-5.** Row 7 is a control: main has it right since #1324, which asks an item with a
stated height. The other rows of FB-5 are at the values of the column "Main". Of the table below, row 25 is a control too
(y 35, 20), and row 26 is at the right edge: x 380 and 360 in a column 400px wide, by the safe self-start of #1324. A
row container in a vertical writing mode answers no baseline, and so does a column, for which main had a number.

**Not right after FB-2t.** M and P as the table of row 62: main 500 (measured at a2ba930c5), after FB-2t 500, right is 300
(§3.10.1, §3.10.2). Such a box is measured before it is told a height, as a table without a known height, and 500px of
content is above the minimum. An earlier draft of this plan had M at 300 on main and P at 300 after. They stay with
`#11-table-first-pass-percentage-height-basis`; `scroll_container_in_a_table_measured_without_a_height` pins 500.

With row 6, three controls stay at 50%: the column has `height: 100px` (T 10 high), the item has `flex: 0 0 60px` (30),
the item is in a vertical writing mode, with `min-height: 20px; max-height: 20px` (10; derived, the others measured).
Without these limits the last one is not about percentages: a vertical item with an `auto` height takes the width of its
container as its inline size, so on main T is 600 high in a column 1200 wide (measured). Row 18 with `height: 10px` in
place of `max-height` is 10 throughout: main has no box to read there and takes 10 above and 0 below, FB-5 takes 15 and
−5. Rows 21 and 31 keep main's height until FB-5, since FB-4 sums over every participating item, as main does.

Row 57, the repetitions of `repeat(auto-fill, 20px)` without a gap in M. AR has landed before FB-3:

| The grid's own limits | Main | After AR | After FB-3 | Why |
|---|---|---|---|---|
| `min-height: 310px` | 15 | 16 | 16 | the smallest number that fulfils 310. From AR on the measured content is 16 rows, so the item is 320 high; main 310 |
| `min-height: 100px`, grown to 300 | 15 | 15 | 5 | the smallest number that fulfils 100 |
| `max-height: 300px`, grown to 300 | 15 | 15 | 15 | the largest number that fits 300 |
| none, grown to 300 | 15 | 15 | 1 | "Otherwise, the specified track list repeats only once." |

AR counts by the grid's limits also in a probe that leaves the limits to the parent (`limits_by_parent`, geometry PR 2):
there they do not size the box, but they still decide the number of rows.

**Left, pinned at main's value** (tests in FB-5, each named after its slot)

| # | Page | Specification | Main | Receiver |
|---|---|---|---|---|
| 32 | outer: the vertical item of row 22; a `vertical-rl` item, `min-height: 20px; max-height: 20px`, holding T | second y 0 | second y 10 | axis slot |
| 23 | outer: a centre row holding a `vertical-rl` table with one empty cell, 40px wide, 10px high; T | row y 5, T y 0 | row y 0, T y 25 | axis slot |
| 25 | `height: 60px; flex-wrap: wrap-reverse; align-items: baseline`: T, T2, each `flex: 0 0 100px` | y 35, 20 by Flexbox §8.3 (§9) | y 15, 0 | `#11-row-flex-wrap-reverse-cross-start-alignment` |
| 26 | a column, `align-items: baseline`, T with `width: 20px` and T2 with `width: 40px`, both `vertical-rl` | x 10, 0 | x 0, 0 | axis slot |
| 27 | outer: a block with `overflow: hidden; max-height: 10px` that holds T; T | block y 5 | y 0 | the clamp slot |

## §6. Tests

| Test | Shows | Where | PR |
|---|---|---|---|
| the existing suites | no value moves outside §5 | — | each |
| rows 45, 79 to 81 | the first commit has the pages at main's values. Row 81 is red with the exact height and without `FIT_SLACK`. Besides: `extent` in one test each for a margin before a break, a float beside the break, a break inside a block inside a block, a broken flex container (`None`), forced breaks in `count` columns, content of 2000 in each column | elidex-layout, tests/multicol_fit.rs; the last group in elidex-layout-multicol, tests/fill.rs | FB-B |
| five tests of tests/multicol_fit.rs and one of tests/formatting_contexts.rs | they pin the end of the search and expect the content after FB-B: 90 for 90.625 in `spanner_starts_after_a_last_block_taller_than_half_the_content`, `spanner_starts_after_a_first_block_taller_than_half_the_content`, `container_holds_a_last_block_taller_than_half_the_content`, `nested_container_holds_its_content_before_an_outer_spanner` and `block_inside_a_broken_wrapper_fits_its_column`; 20 for 20.625 in `every_display_value_keeps_its_layout_and_its_measure` (`MULTICOL`). `assert_found`, which allows 1px, becomes an equality but in `lines_after_a_short_block_are_still_balanced` | elidex-layout | FB-B |
| rows 34 to 45, then 47 to 51 | the first commit has the pages and their controls at main's values, the second makes 48 to 51 right; 47 is right by the grid-limits PR and stays | elidex-layout, a new file | FB-2 |
| rows 56, 59 to 61 | the first commit has the pages at main's values; row 45 and a container with one segment stay | elidex-layout-multicol, tests/spanner.rs | FB-M |
| rows 46, 52 to 54, 62 to 78 | the first commit has the pages at main's values; the weighted mean at both ends, where the table is as high as the base sizes and as the reference sizes; the three branches of §3.10.5 are rows 53, 66 and 67 | elidex-layout; the distribution alone in elidex-layout-table | FB-2t |
| row 58 | the table of §7.1, one case per cell | elidex-plugin for the count, elidex-layout for the pages | AR |
| rows 1 to 5, 30 | right before any change. Block and flex dispatch, as in tests/auto_main_size.rs | elidex-layout-flex, tests/baseline.rs | FB-1 |
| P-split | `item_placements` gives the position F4 had on main: row, column, both reverses, wrap, `wrap-reverse`, auto margins on each axis, each `justify-content` with positive and negative free space, rtl; and `place_collapsed` with each `align-items` | elidex-layout-flex | FB-1 |
| rows 6, 55, 57, and the controls of 6 | red first; rows 34 to 42, 46, 53, 54, 56, 62, 63 and 65 stay in M | elidex-layout | FB-3 |
| rows 7 to 14, 16, 21 to 23, 25 to 29, 31 to 33 | one fixture per row, through `layout_tree`; the first commit has them at main's values | elidex-layout, a new file | FB-5 |
| T-count | the first two rows of §4.4's count table at depths 1, 4 and 8, in layouts and not in time; the centre chain; a chain that alternates; the first chain with a collapsed item in each row, with items that flex and without | elidex-layout, with `TRACK_CHILD` and `TRACK_TOTAL` | FB-5 |
| T-functions | the second table of §4.3, per container kind: a participating item first, later, on the second line only, with an auto cross margin, none; two groups, with and without one of the container's direction, on the first line and on the second; a first line with struts only; all items collapsed; `order` reversed; both reverses; `wrap-reverse` | elidex-layout-flex | FB-4 for one shared baseline, FB-5 |
| T-groups | `baseline_compatible` over all pairs of the five writing modes: horizontal-tb; vertical-rl and sideways-rl; vertical-lr and sideways-lr | elidex-layout-block | FB-5 |
| T-edges | a table with collapsed borders beside T: distance from the returned edges | elidex-layout | FB-5 |
| T-no-stored | a baseline row laid out twice with an item's size changed between. And no production file of the crate reads a layout output: it calls none of `output`, `output_mut` and `take_output` of `EcsDom` (since #1349 the way to a stored box), with or without a type argument, and names no borrowed component: `&`, an optional `mut`, any path, `LayoutBox`. Control: the same matcher hits both reads main has, `output::<LayoutBox>` in lib.rs and `output::<elidex_plugin::LayoutBox>` in baseline.rs, and in a sample text `get::<&LayoutBox>` | elidex-layout-flex | FB-5 |
| rows 15, 17 to 20 | red first; rows 21, 30 and 31 stay at main's values | the file that FB-5 extends | FB-4 |

A test reads the baseline of its font from a T laid out alone and puts it in place of 15. Supported surface: Flexbox
§8.3, §8.5, §9.4 and §9.8 on the axes built here, and the readers of §4.2 on a set height; no WPT subset before the WPT
gate exists.

## §7. Pull requests, files and order

**No page is worse than main after any PR.** This is a condition for accepting each of them.

| PR | Its question | Content | Changes | Production / tests, lines (estimate) | Read by |
|---|---|---|---|---|---|
| **FB-1**, #1357 | none: a move of code | `item_placements`, `place_items`, `placing_input`, all in algo.rs; `position_items` calls the first two and keeps its signature, so its two callers, lib.rs and `place_collapsed` in rounds.rs, stay. It keeps no outcome that nobody reads | nothing | 90 / 200 | the PM |
| **FB-B**, #1245 | how high is a balanced column? | the rule of §4.2 in `fill_columns_balanced`; `extent` on `ColumnFragment`, `StackResult` and `LayoutOutcome`; `FIT_SLACK`. Closes `#11-multicol-balance-ends-within-one-pixel` | rows 45, 79 to 81, and the spanner in rows 51 and 60 | 70 / 180 | the PM |
| **FB-M**, #1359 | what does a segment of columns get around a spanner? | the rule of §4.2 in `layout_multicol` and `layout_normal_segment`. Closes `#11-multicol-balance-before-spanner` | rows 56, 59 to 61 | 30 / 120 | the PM |
| **FB-2** | is the height known? | `SizeOrigin`, places 1, 2, 4 and 6 to 8 of §4.2, and the two that assign | rows 48 to 51; the gap of row 48 is right since #1303 (read) | 105 / 260 | code gate |
| **FB-2t** | how high are the rows of a table? | place 9: §3.10.5; the stated height of a row (§3.10.1) and the percentage of a row group; §3.10.2 for cells with a percentage height | rows 52 to 54, 63 to 73, 76 to 78 | 145 / 390 | code gate |
| **AR** | how often does a track list repeat? | §7.1: `compute_auto_repeat_count` in elidex-plugin and the grid's callers | row 58, and row 57 in part | 60 / 160 | the PM |
| **FB-3** | may a percentage resolve? | `main_is_definite`; one new fact on `FlexItem`: the basis is definite (the third condition reads `cross_is_own_inline`, which geometry PR 2 brings); else the origin is `Set`. Closes `#11-column-flex-item-height-always-definite` | rows 6, 55, 57 | 30 / 150 | code gate |
| **FB-4** | how is a line summed? | `line_baselines` with signed distances and one shared baseline as an `Option`, called in `layout_lines`; `shared_baseline` | rows 15, 17 to 20 | 60 / 130 | the PM |
| **FB-5** | whose baseline, and from where? | the item's writing mode on `FlexItem`; the groups, and with them which items are collected; the other functions of §4.3; outcomes kept; the one request and the rule of §4.4; both stored reads go | rows 7 to 14, 16, 21, 22, 28, 29, 31, 33 | 170 / 520 | code gate |

**What the author of a page sees after each PR:**

- FB-1: nothing.
- FB-B: a box with balanced columns ends where its text ends; the strip of up to 1px below it, more in long texts, goes.
- FB-M: text above a full-width heading in columns is spread evenly over the columns, and the columns below it no longer
  run out of the bottom of the box.
- FB-2: in an absolutely positioned box with a minimum height, percentage rows of a grid, columns and vertical text use
  that height; a percentage row works in a grid that is as high as its content.
- FB-2t: a height on a table row works; the rows of a table with a height share it as CSS says; percentage heights of
  cells no longer make the table higher than it was told to be.
- AR: `repeat(auto-fill, …)` makes as many tracks as `min-height` or `max-height` asks for.
- FB-3: a percentage height in a column's item that is as high as its content no longer squeezes the content; it counts
  as `auto`.
- FB-4: items with negative margins, or higher than their limit, make a line as high as CSS says, and stand flush in it.
- FB-5: items aligned by baseline line up by their real first line of text, also with a stated height or a relative
  offset; vertical text no longer pushes horizontal text down.

- **FB-2 changes a page only as a repair**: for a box whose height is known and not definite, and for a grid with
  percentage rows whose height is not definite (two pages of docs/plans/2026-12-grid-block-size.md §5: rows `10% 20px`
  in `min-height: 300px` go from 20, 20 to 30, 20; a row `minmax(auto, 50%)` with a 40px scroll container from 40 to
  20). Before it starts,
  the driver or a reviewer reads the source of places 1, 2 and 8.
- **FB-2, AR and FB-3 rely on the two grid PRs, which are on main by then.** They built more than this
  plan expected of them (§4.2, "On main since #1303"): the free space, the row gap and `align-content` use a height that
  the parent set too, so row 47 and the gap of row 48 are right before FB-2, and rows 34, 35 and 37 do not need it for
  FB-3. What FB-2 changes in the grid is the percentage rows (rows 36, 48, 49). AR needs the grid-limits
  PR for the height of the box (§7.1). No row here has content in an `fr` row of unknown height, so none expects a
  number that the first defect hides.
- **FB-B is before FB-M**: FB-M hands on what is left of a height, and with columns up to 1px too high a block that fits
  exactly would go to the next column. FB-B needs nothing from FB-1. Its PR text names the pages that keep `high`
  (§4.2).
- **FB-M is directly before FB-2**: FB-2 hands a height to columns that had none, and by the old way row 51 would lose
  its balanced columns before the spanner. It changes a container with a stated height, which FB-2 may not.
- **FB-2t is by itself** because it builds an algorithm, where FB-2 only hands a value on. It is before FB-3: without it
  row 46 would go to 150, 150 in M. It changes tables with a stated height, among them every one with rows of different
  heights (row 65). Its PR text says that the rest of the height is shared in equal parts. The stated height of a row is
  part of it: without it row 74 would go to 140, 160, and as a PR before it, it would give 214, 86.
- **AR is before FB-3**: without it the first three grids of row 57 would go to one repetition.
- **Which items are collected is in FB-5** because it goes with the groups: a sum over items that no longer align with
  each other is the size of nothing.

### §7.1 AR: the number of repetitions

`#11-grid-auto-repeat-ignores-min-and-max-size` (§8). The rule is §7.2.3.2: "if the grid container has a definite
preferred size or maximum size in the relevant axis, then the number of repetitions is the largest possible positive
integer that does not cause the grid to overflow the content box of its grid container taking gap into account"; "if the
grid container has a definite minimum size in the relevant axis, the number of repetitions is the smallest possible
positive integer that fulfills that minimum requirement"; else one. `compute_auto_repeat_count` gets a `TrackRepeat`:
a size to fit, a size to fulfil, or none. `auto_repeat_space` makes it for each axis, and `expand_with_names` and
`auto_repeat_range` get the same value. The width that a block-level grid takes from its containing block is definite by
Sizing §2, whose definition includes "stretch-fit"; it is a stated size here. A width that was shrunk to fit is not: it
came from the content, so the grid's own style decides.

`compute_grid_intrinsic`, which measures the content for that width, counts by the same rule, without a size from the
parent, so the measured width has the columns of the layout. A percentage limit on the inline axis is cyclic there and
no limit; it applies to the measured width afterwards, so with one `layout_grid` counts what fits that width. A percentage
gap is 0 in that measure and is resolved against the container in `layout_grid`, so there the two numbers can differ.

**Left** (`#11-grid-auto-repeat-counts-a-fitted-width`): a grid item that is not stretched, an item of a flex container
and an absolutely positioned grid get their content's width as an assigned one, so there the count fits that width.

The number is between 1 and 10,000. The specification says that "the UA must floor the track size to a UA-specified
value to avoid division by zero" and suggests 1px, which is the floor here: for the count only, and only for a repeated
track with a definite size. With neither function definite there is one repetition. A percentage counts only against
a definite size; where a maximum or a minimum decides, it is `auto` (§7.2.1). The layout adds the tracks up in `f64`, so
the size of n repetitions gives n again. A size may miss a whole number only by the rounding of `f32`, 5 in 10 million
of the size, so tracks of 100px fit 99 times in 9999.95px.

docs/plans/2026-11-grid-track-lengths.md has the same rule among its fixtures (three repetitions of 35px for a minimum
of 100px); AR builds it, and that plan keeps it.

The page: `repeat(auto-fill, 20px)`, gap 10px, 100px as the size, so n tracks take 30n − 10. Columns: an `inline-grid`;
rows: a block-level grid; each with the sizes of its form only. An item in the last explicit track shows the number for
`auto-fill`. Main is measured.

| Form | After AR, `auto-fill` and `auto-fit`, columns and rows | Main, `auto-fill` columns | Main, `auto-fill` rows |
|---|---|---|---|
| stated size 100 | 3 (80; four take 110) | 3 | 3 |
| only a maximum of 100 | 3 | 1 | 1 |
| only a minimum of 100 | 4 (110) | 3 | 1 |
| none of them | 1 | 1 | 1 |
| a minimum of 160, a maximum of 100 | 5 (140): the minimum wins (CSS 2 §10.7), so the content box is 160 | 5 | 1 |

`auto-fit` "behaves the same as auto-fill, except that after grid item placement any empty repeated tracks are
collapsed". With two items and three or more repetitions the tracks take 50, not 80, 110 or 140. On main two items of
an `auto-fit` grid stand side by side, x 0 and 30, in the three forms where `auto-fill` has more than one column, and
below each other in the other two. For rows they are at y 0 and 30 in every form, so there the page does not show the
number, before or after.

**The height of the box** in the page for rows. On main a grid ignores its own limits; the grid-limits PR corrects that
before AR, and AR relies on it in the forms with a minimum:

| Form | Main, `auto-fill` / `auto-fit` | After the grid-limits PR | After AR |
|---|---|---|---|
| stated size 100 | 100 / 100 | the same | the same |
| only a maximum of 100 | 20 / 50 | the same | 80 / 50 |
| only a minimum of 100 | 20 / 50 | 100 / 100 | 110 / 100 |
| none of them | 20 / 50 | the same | the same |
| a minimum of 160, a maximum of 100 | 20 / 50 | 160 / 160 | the same |

With `auto-fit` and one repetition the second item is in an implicit row, so the box is 50 high too. An `inline-grid`
with only a minimum of 100 is 100 wide on main and 110 after AR with `auto-fill`.

### §7.2 Order

Geometry PR 2, the flexible lengths of §9.7, collapsed items, FB-B, the grid-limits PR, the flexible-rows PR, FB-1 →
FB-M → FB-2 → FB-2t → AR → FB-3 → FB-4 → FB-5 → the PR of `#11-row-flex-wrap-reverse-cross-start-alignment`, by itself
(PM 3014) → K2 (flex). PR 5 stands where the umbrella's §10.1 has it, before this unit; the second row of §4.4's table
is for the case that it lands later. FB-B landed before FB-1, from which it needs nothing. A2a was to come before FB-1
and is not built; no PR here needs it. The grid half of the slot is another unit, before K2 (grid).

**The files, with the PRs that land first** (read at the commits named; all are on main now):

| Lands first | Files of the flex crate that it changes | What it means here |
|---|---|---|
| geometry PR 2, `layout-block-level-inline-geometry-pr2` at df7fc637f | algo.rs (`layout_items_cross`), helpers.rs, lib.rs, main_size.rs | F3 asks for fit-content where the cross axis is the item's inline axis (`cross_is_own_inline`). It also changes the lib.rs of block, grid, multicol and table, and block/mod.rs, block/sizing.rs and positioned/layout.rs, which FB-B, FB-M, FB-2 and FB-2t touch |
| §9.7, `layout-flex-flexible-lengths` at 4bda0423f | algo.rs, flexible_lengths.rs, helpers.rs, lib.rs, main_size.rs | `resolve_flexible_lengths` leaves algo.rs for its own file. No PR here changes it |
| collapsed items, `layout-flex-collapsed-items` at bb0f136af | algo.rs, lib.rs, main_size.rs, rounds.rs | the steps from the main size to the line offsets move from `layout_flex` to `layout_lines` in rounds.rs, and `LineGeometry` owns its values. `layout_flex` keeps the sorting, stretching, placing and the container's baseline |
| the two grid PRs | none | the grid's lib.rs, helpers.rs and track.rs, which FB-2 and AR touch; FB-B adds one line to lib.rs |

So the PRs here change, in the flex crate:

| PR | Files |
|---|---|
| FB-1 | algo.rs |
| FB-B | lib.rs (one line where a `LayoutOutcome` is made). Its other files: the block crate's lib.rs, block/mod.rs, block/children/mod.rs and stack.rs; multicol's fill.rs |
| FB-2 | algo.rs (`layout_items_cross`, `placing_input`) |
| FB-3 | algo.rs, helpers.rs (`collect_flex_items`), lib.rs (`FlexItem`) |
| FB-4 | baseline.rs, algo.rs (`compute_line_cross_sizes`, `cross_align_offset`, `LineGeometry`), rounds.rs (`layout_lines`, `place_collapsed`), lib.rs (the container's baseline) |
| FB-5 | the files of FB-4 and helpers.rs; `read_item_baselines` goes, with its call in `layout_lines` |

The branch that lands second merges main. No file here is over 1000 lines. The largest are the table's lib.rs (965, and
940 after geometry PR 2) and the grid's (936 and 918). FB-2t puts the distribution of §3.10.5 in a file of its own, so
that the first stays below.

## §8. Slots

- `#11-flex-grid-baseline-fallback-reads-stored-box`: FB-5 closes the flex half. To append: "Flex half closed by
  docs/plans/2026-12-flex-baselines.md, §4.3. The grid half also takes this: `item_baseline` uses an item's baseline as
  a distance on the x axis. Page: `display: grid; grid-template-columns: 100px; justify-items: baseline` with a 20px
  line (baseline 15) and a 40px line (30) below it: the first is at x 15 and should be at 0, since on that axis both are
  synthesized from the same edge (CSS Align 3 §9.1; derived). And it has one shared baseline per row and per column,
  where CSS Align 3 §9.2 has one per block flow direction: it takes `baseline_compatible` as its condition. Page:
  `display: grid; grid-template-columns: 100px 100px; align-items: baseline` with a `vertical-rl` item, `min-height:
  40px; max-height: 40px`, holding the 40px line, and the 20px line: the second is at y 15 and should be at 0
  (derived)."
- `#11-column-flex-item-height-always-definite`: closed by FB-3, its first trigger; rows 6, 55 and 57.
- `#11-flex-collapsed-item-strut-second-round`: closed by the PR of collapsed items, before FB-1; row 24.
- `#11-row-flex-wrap-reverse-cross-start-alignment`, to append: "Baselines too: `height: 60px; flex-wrap: wrap-reverse;
  align-items: baseline` with a 20px line (15) and a 40px line (30), each an item with `flex: 0 0 100px` so that they
  share a line, has them at y 15 and 0 (measured at 505c27e59); from the cross-start edge, the bottom, they belong at 35
  and 20 by Flexbox 1 §8.3 (derived); CSS Align 3 §9.3 can be read otherwise, see docs/plans/2026-12-flex-baselines.md
  §9. If that reading is chosen, this slot also takes the items whose start side is not the cross-start side of the
  line: a `vertical-rl` item, `direction: rtl; min-height: 20px; max-height: 20px`, beside a 40px line belongs at y 20
  (derived)." Its trigger is "FB-5 has landed".
- `#11-multicol-balance-before-spanner`: closed by FB-M (#1359), its trigger; rows 56 and 59 to 61.
- `#11-table-first-pass-percentage-height-basis`, to append: "Built by FB-2t of docs/plans/2026-12-flex-baselines.md for
  a cell with a percentage height in a table whose height is known: measured at `auto`, its percentage children at
  `auto`, or at 0px if they are scroll containers. Still open: the 0px case in a cell whose own height is `auto`, with
  or without a height of the table. Page: a table with `height: 300px` and a cell without a height that holds a block
  with `height: 100%; overflow: auto` and 500px of content: the row is 500 high and should be 300 (derived, not run)."
- `#11-resumed-flex-grid-table-one-row-per-fragment`, `#11-flex-column-break-leaves-out-padding` and
  `#11-in-flow-child-fragmentainer-ignores-position`, to append to each: "A balanced line of columns with such a break
  keeps the height at which the search ends, up to 1px or more too high (FB-B of
  docs/plans/2026-12-flex-baselines.md, §4.2). The PR that closes this slot makes `extent` known, or no larger than the
  column, there."
- The five column slots of #1192 whose trigger is a change to a cross size stay with PR 5.

The texts below are those the slots were opened with. Closed since: `#11-grid-flexible-rows-in-indefinite-height` by
#1307, `#11-grid-container-min-max-height-not-applied` by #1303, `#11-multicol-balance-ends-within-one-pixel` by #1245.

> **New: `#11-grid-auto-repeat-ignores-min-and-max-size`** — Owner Layout, Re-eval-date 2027-02-28.
> **Defect** (CSS Grid 2 §7.2.3.2). `compute_auto_repeat_count` in
> crates/core/elidex-plugin/src/computed_style/grid.rs takes one size and rounds down, and `layout_grid` in
> crates/layout/elidex-layout-grid/src/lib.rs gives it 0 for rows without a definite height: neither asks for
> `min-height` or `max-height`. Page: a block-level grid, `grid-template-rows: repeat(auto-fill, 20px); row-gap: 10px`,
> `height: auto` unless stated:
>
> | Form | Specification | Main, measured at 505c27e59 |
> |---|---|---|
> | `height: 100px` | 3 | 3 |
> | `max-height: 100px` | 3 | 1 |
> | `min-height: 100px` | 4 | 1 |
> | none of them | 1 | 1 |
>
> Columns take the size that the limits leave as if it were stated: an `inline-grid` with `min-width: 100px` has 3 and
> should have 4, with `max-width: 100px` 1 and should have 3 (measured). Why a PR of its own: the defect needs no flex
> container, and the fix is in elidex-plugin. Trigger: FB-2 of docs/plans/2026-12-flex-baselines.md has landed, before
> FB-3. Plan: §7.1 there.

> **New: `#11-grid-flexible-rows-in-indefinite-height`** — Owner Layout, Re-eval-date 2027-01-31. **Defect** (CSS Grid 2
> §12.7, §12.5). In a grid whose height is `auto` a `1fr` row is 0 high and its content overflows. §12.7: "Otherwise, if
> the free space is an indefinite length: The used flex fraction is the maximum of: For each flexible track, if the
> flexible track’s flex factor is greater than one, the result of dividing the track’s base size by its flex factor;
> otherwise, the track’s base size. For each grid item that crosses a flexible track, the result of finding the size of
> an fr using all the grid tracks that the item crosses and a space to fill of the item’s max-content contribution." The
> base size is not 0: §12.2 gives a track with a `<flex>` value the minimum `auto`, and §12.5 step 4 sizes it for its
> items. Pages: a block-level grid, `height: auto`, one block with a 20px line in each row.
>
> | Page | Base sizes (§12.5) | Flex fraction (§12.7) | Specification: rows, grid | Main: rows, grid |
> |---|---|---|---|---|
> | `grid-template-rows: 1fr` | 20 | max(20; 20/1) = 20 | 20; 20 | 0; 0 (measured at 505c27e59) |
> | `1fr 20px` | 20, 20 | max(20; 20/1) = 20 | 20, 20; 40 | 0, 20; 20 (measured) |
> | `1fr 2fr` | 20, 20 | max(20, 20/2; 20/1, 20/2) = 20 | 20, 40; 60 | 0, 0; 0 (derived) |
> | `1fr 20px`, `min-height: 300px` | 20, 20 | 20 gives 40, below 300. Again with 300: (300 − 20)/1 = 280 | 280, 20; 300 | 0, 20; 20 (derived) |
> | `1fr 2fr`, `max-height: 50px` | 20, 20 | 20 gives 60, above 50. Again with 50: 50/3 = 16.7 is below the base of row 1, which is then inflexible (§12.7.1 step 4): (50 − 20)/2 = 15 | 20, 30; 50 | 0, 0; 0 (derived) |
>
> The last two follow this sentence of §12.7: "If using this flex fraction would cause the grid to be smaller than the
> grid container’s min-width/height (or larger than the grid container’s max-width/height), then redo this step,
> treating the free space as definite and the available grid space as equal to the grid container’s inner size when it’s
> sized to its min-width/height (max-width/height)." They also need `#11-grid-container-min-max-height-not-applied`.
> **Sites**, in crates/layout/elidex-layout-grid/src: lib.rs, `layout_grid` passes `block_available.unwrap_or(0.0)` to
> `resolve_tracks`, so an indefinite space is a definite zero; track.rs, `resolve_tracks` takes a plain `f32`,
> `initialize_track` gives `Fr` no intrinsic minimum, `resolve_intrinsic_sizes` therefore skips it, and `distribute_fr`
> has no case for an indefinite space. The missing minimum also holds for columns, in a definite space:
> `grid-template-columns: 1fr 1fr; width: 100px` with an 80px wide box in the first gives 50 and 50 and should give 80
> and 20 (derived). Not owned by another plan: row 2 and PR 4 of docs/plans/2026-12-intrinsic-contribution-producer.md
> apply §12.7 to the intrinsic width (`compute_grid_intrinsic`), not to rows; docs/plans/2026-11-grid-track-lengths.md
> is about the values of tracks. Trigger: its PR, before FB-1 of docs/plans/2026-12-flex-baselines.md (PM 3066).

> **New: `#11-grid-container-min-max-height-not-applied`** — Owner Layout, Re-eval-date 2027-01-31. **Defect** (CSS 2
> §10.7; CSS Grid 2 §12.2: "In all cases, clamp the available grid space according to the grid container’s
> min/max-width/height properties, if they are definite."). `layout_grid` in crates/layout/elidex-layout-grid/src/lib.rs
> takes `used_block.unwrap_or(total_row_size)` as its block size and applies no limit, and `resolve_explicit_height`,
> which gives it a stated height, applies none either. So the limits work only where the parent sizes the box: a flex
> item, an absolutely positioned box, a grid item that is stretched or has a stated height. They are ignored for a grid
> that is a block-level child, a float, an `inline-grid`, a spanner, or a grid item with `height: auto` that is not
> stretched (read). Pages: a block-level grid in a plain block.
>
> | Page | Specification | Main |
> |---|---|---|
> | one 20px row, `min-height: 300px` | h 300 | 20 (measured at 505c27e59) |
> | one 100px row, `max-height: 50px` | h 50 | 100 (derived) |
> | one 20px row, `height: 100px; min-height: 300px` | h 300 | 100 (derived) |
> | one 20px row, `min-height: 300px; align-content: center` | h 300, row y 140 | h 20, row y 0 (derived) |
> | rows `20px 1fr 20px`, empty items, `min-height: 300px` | middle row 260 (§12.7) | 0 (derived) |
>
> The same in an absolutely positioned box: its height is right, but the rows do not use it: row y 0 and a middle row of
> 0 (measured). A probe whose parent applies the limits (`limits_by_parent`, geometry PR 2) keeps the content's size.
> **In part owned**: row 5 and PR 4 ("vertical limits") of docs/plans/2026-12-intrinsic-contribution-producer.md have
> the same defect for the used width of a grid in a vertical writing mode, at the same line (43×57 on main, should be
> 80×57 with a minimum and 25×57 with a maximum, measured there). The fix is one, on the block axis; its PR takes that
> row over. Trigger: its PR, after `#11-grid-flexible-rows-in-indefinite-height` and before FB-1 of
> docs/plans/2026-12-flex-baselines.md (PM 3066).

> **New: `#11-multicol-balance-ends-within-one-pixel`** — Owner Layout, Re-eval-date 2027-01-31. **Defect** (CSS
> Multicol 1 §2: columns "are balanced and shortened to fit their content"). `fill_columns_balanced` in
> crates/layout/elidex-layout-multicol/src/fill.rs stops its search when the bounds are less than 1px apart, or after
> ten steps, and returns the upper one as the height of the columns. Page: `columns: 2; width: 100px` with ten 20px
> blocks, a spanner 20px high and ten more blocks: the spanner is at y 100.78 and the box is 221.56 high; they should be
> 100 and 220 (measured at 505c27e59). With 100 blocks of 40px the columns are 2001.95 high and should be 2000
> (derived). The fix: the columns take the height of their tallest content when the search has ended. Closed by FB-B of
> docs/plans/2026-12-flex-baselines.md, §4.2 there. Trigger: FB-B, before FB-M.

> **New: `#11-multicol-forced-breaks-make-columns-too-high`** — Owner Layout, Re-eval-date 2027-02-28. **Defect** (CSS
> Multicol 1 §8.2: "Overflow columns can affect the height of the multicol container", with a container "made tall
> enough to accommodate" the tallest one). Where forced breaks make more columns than `column-count`, no height passes
> the search of `fill_columns_balanced`, and the columns are as high as the whole content. Page: `columns: 2` with three
> 50px blocks, each with `break-after: column`: 150 high, and should be 50 (derived, not run). Why later: it is about
> the number of columns, and FB-B of docs/plans/2026-12-flex-baselines.md does not change which heights pass. Trigger: a
> PR that changes the search, or `#11-forced-break-of-first-or-last-child-not-propagated`.

> **New: `#11-continued-box-repeats-its-start-edge`** — Owner Layout, Re-eval-date 2027-02-28. **Defect** (CSS Break 3
> §5.4, `slice`, the initial value: "no border and no padding are inserted at a break"; §5.2: "any margins adjoining the
> break are truncated to zero"). `layout_block_inner` in crates/layout/elidex-layout-block/src/block/mod.rs places the
> content of a block that continues in the next column or page below its margin, border and padding at the start, as in
> the first fragment. The space it gives the children leaves the edges out there, so the content also stands out at the
> end. Page: `columns: 2; column-fill: auto; height: 100px` with a block, `padding-top: 20px`, that holds nine 20px
> blocks: in the second column the first of them is at y 20 and the last ends at 120; they should be at 0 and 100
> (derived, not run). Why later: it changes every box that is broken, on pages too. Trigger: work starts on
> `#11-in-flow-child-fragmentainer-ignores-position` or `#11-placed-before-a-break-keeps-its-margin`, or a PR changes
> the edges of a broken box.

> **New: `#11-table-without-cells-ignores-row-height`** — Owner Layout, Re-eval-date 2027-02-28.
> **Defect** (CSS Tables 3 §3.10.1). `layout_table` in crates/layout/elidex-layout-table/src/lib.rs returns for a table
> without any cell before it sizes the rows. Page: a table with `height: auto` and one row, `height: 100px`, without a
> cell: the table is 0 high and should be 100 (derived, not run). Why later: such a table has no columns either, and the
> early return also decides its width and drops its bottom caption (`#11-table-bottom-caption-dropped-without-cells`).
> Trigger: a PR that changes that return, or that slot.

> **New: `#11-table-vertical-cell-measured-at-table-height`** — Owner Layout, Re-eval-date 2027-02-28.
> **Defect** (CSS Tables 3 §3.10.2: in the first pass "cell heights are considered auto"). `layout_table` in
> crates/layout/elidex-layout-table/src/lib.rs gives a cell in a vertical writing mode the smaller of the table's known
> height and the cell's width as its space (since FB-2t of docs/plans/2026-12-flex-baselines.md; the height alone
> before), and the cell fills it. Page: a table with `width: 400px; height: 300px; border-spacing: 0`, an empty
> `vertical-rl` cell in the first row, a cell with a 20px line in the second: the table is 320 high and should be 300
> (derived, not run). Why later: the space of such a cell is that of an orthogonal flow without a definite size, which
> `#11-orthogonal-flow-indefinite-available-space` builds. Trigger: that slot is closed, or a PR changes the first cell
> loop of `layout_table`.

> **New: `#11-baseline-answer-has-no-axis`** — Owner Layout, Re-eval-date 2027-02-28. **Defect** (CSS Align 3 §9.1:
> "Each box, for a given axis, has potentially a first baseline set"). A baseline answer is one number without an axis.
> (1) Blocks: `stack_block_children` in a vertical writing mode adds x edges to a child's y. Page: a baseline row with
> two `vertical-rl` items, each holding a `horizontal-tb` block with a 20px line (baseline 15), the first block with
> `padding-left: 10px`: the second item is 10px too low. (2) Tables and grids in a vertical writing mode answer a
> distance on x. Page: a centre row with a `vertical-rl` table, one empty cell 40px wide and 10px high, beside a 20px
> line in a baseline row: the line is at y 25 and should be at 0. (3) Flex aligns no item on a vertical main axis and
> answers "none" in a vertical writing mode. Page: a column with `align-items: baseline` and two `vertical-rl` items
> with one line, `width: 20px` and `width: 40px`: x 0 and 0, should be 10 and 0. Main's numbers are measured at
> 505c27e59. Why later: a second axis has to be answered by every formatter and asked for by every reader, and all pages
> known have a box in a vertical writing mode. Trigger: K2-1 of docs/plans/2026-12-k2-flex-plan.md has landed, which
> makes the answer one type at one place.

> **New: `#11-scroll-container-baseline-not-clamped`** — Owner Layout, Re-eval-date 2027-02-28.
> **Defect** (CSS Align 3 §9.1: "if the position of a scroll container’s first/last baseline is outside its border edge,
> that baseline’s position is clamped to the border edge"). Flex clamps since FB-5, no other
> formatter does. Page: a baseline row with a block, `overflow: hidden; max-height: 10px`, that holds a 20px line
> (baseline 15), beside the same line: the block is at y 0 (measured at 505c27e59) and should be at 5. Why later: it is one rule for the other formatters, and their baselines
> have no single place of return until K2-1. Trigger: K2-1 of docs/plans/2026-12-k2-flex-plan.md has landed.

> **New: `#11-last-baseline-alignment-missing`** — Owner Layout, Re-eval-date 2027-02-28.
> **Gap** (CSS Align 3 §§4.2, 9.2, 9.3; Flexbox 1 §8.5, main-axis step 2). Since #1324 `last baseline` is a value, and
> an item with it is placed by its fallback alignment, safe self-end. Since FB-5 such items are the sources of the
> container's first baseline if none is aligned by its first one, by the first baseline they answer. No formatter answers
> a last baseline, and no items share one. Page: a row with `align-items: last baseline` and two items with different
> distances from their last line to their bottom border edge: the last lines should be at one height (derived, not run).
> Why later: a second answer from every formatter. With it, boxes of opposite block flow direction and opposite
> preference share a baseline (CSS Align 3 §9.2): `baseline_compatible` then takes the preferences too. Trigger: a PR
> that gives the answer an axis or a second baseline.

## §9. Open question

**At which edge of the line does a group stand?** Flexbox §8.3 says "flush against the cross-start edge of the line"; PM
3020 says the same. Align §9.3 says by "its fallback alignment", which for a first baseline is "safe self-start" (§4.2):
the start side of the item, not of the container. Main measures from the top of the line, and this unit leaves that as
it is. The two readings differ wherever an item's start side is not the line's cross-start side, and **no changed row of
§5 depends on them** (derived):

- An item in a vertical writing mode whose inline start is the bottom: `vertical-rl` or `vertical-lr` with `direction:
  rtl`, its own or inherited from the container, and `sideways-lr` with `ltr`. Page: in outer, a `vertical-rl` item,
  `direction: rtl; min-height: 20px; max-height: 20px`, holding T, beside T2: y 0 by Flexbox and after FB-5, 20 by
  Align, 15 on main by one shared baseline (measured).
- A container in a vertical writing mode with `direction: rtl` and a horizontal main axis: cross-start is the bottom,
  the start side of a horizontal item the top.
- `wrap-reverse`, where cross-start is the bottom and the start side of a horizontal item the top. Row 25, two items
  with `flex: 0 0 100px` on one line: 35 and 20 by Flexbox, 15 and 0 by Align and on main.

Recommended: decide it before the PR of `#11-row-flex-wrap-reverse-cross-start-alignment`, which turns that edge. PM
3020's basis, that Align supersedes, would give self-start; then row 25 is right on main, and that slot's addition falls
away but for the first page above.

## §10. What was checked, and what was not

- **Read at 56f062894** (crates/layout as at the base): the flex crate's production files and tests/baseline.rs. **At
  121ac325d** (the base differs only in the flex crate and tests): `layout_block_inner`, `stack_block_children`,
  `dispatch_layout_child`, the packer's baseline, the table's row baselines, grid's `item_baseline` and fallback.
- **Read at 505c27e59**: the code around the places of §4.2, not each of the 132 hits. **At 2d9f778ea**: grid's, flex's,
  multicol's and the table's lib.rs, the table's structure.rs, multicol's fill.rs, the block crate's block/mod.rs and
  inline_geometry.rs. `inline_geometry` there asks for the height already.
- **Specification**, by `.claude/tools/webref body`: css-flexbox-1 §1.2, §2, §4.4, §8.3, §8.5, §9.4, §9.6, §9.8;
  css-align-3 §1.1, §4.2, §9.1 to §9.3; css-sizing-3 §2 and §5.2.1; css-writing-modes-4 §3.2 and §7.3.1; css-grid-2
  §7.2.1, §7.2.3.2, §11.5, §12.2, §12.4, §12.5, §12.7; css-gaps-1 §2.3; css-multicol-1 §2, §6.1, §7, §7.1, §8.2; css-break-3 §4, §5.2, §5.3;
  css-tables-3 §3.10.1, §3.10.2, §3.10.5, §3.10.6.
- **After the base**: #1215 (505c27e59) changes no line of the flex crate, and in the block crate only lines whose sole
  content is an empty inline box, which no page here has. Geometry PR 2 changes inline sizes in vertical writing modes,
  and its last fix the cross size of a vertical item with an `auto` height. So rows 2, 3, 16, 21 to 23, 26, 28 to 33,
  38, 39 and 50, the first page of §9 and the pages with a vertical item in §8 are measured on the main that has it; a
  number measured before that does not count for them. The PR of collapsed items (bb0f136af) changes row 24 only: no
  other page has a collapsed item. The PR of §9.7 (4bda0423f) changes none: every flexed item here is alone or does not
  flex. Of the two grid PRs there was no code when this was written; they are read at a132c6239 for places 3 and 4 only.
- **For FB-B, read at 03d7f3e76**: multicol's fill.rs and lib.rs, `stack_block_children`, `layout_block_inner`, the
  fragmentation of flex, grid and table, `GridItemSizing::resolve`, `emit_column_rules`. The tests that pin a height
  where the search ends: a search of crates/layout, crates/shell and elidex-render for the binary fractions .5625, .625,
  .78 and the like finds only the six of §6. The numbers of rows 79 to 81 come from a small script that does the search
  and the fill in f32; nothing was built.
- **Not read**: which existing tests pin a value of a changed row, beyond their names, but for FB-B; A2a.
- **Measured** by the driver at 505c27e59: what the head of §5 says, §7.1, and main's counts of §4.4 at depths 1, 4 and
  8 in the first two rows of the table. Every number after a change is derived.
