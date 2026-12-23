# The flex baseline fix: which item's baseline a flex container uses, and where it reads it

Layout · per-PR plan, draft 3, 2026-12-24 · PM 3007, PM 3014, PM 3020 · the flex half of
`#11-flex-grid-baseline-fallback-reads-stored-box`, and `#11-column-flex-item-height-always-definite`

**Base**: crates/layout at main 5d001d138 (#1217, the row-height PR). **Above it**: the umbrella,
docs/plans/2026-12-layout-reuse-within-pass.md at 9bc8d2f0a on branch `layout-k2-flex-plan`. **After it**: K2 (flex),
docs/plans/2026-12-k2-flex-plan.md at 8cbc053ef on that branch, which calls three functions of this unit (§4.3).

**Words.** "Read" is a fact taken from the source at the base. "Derived" is worked out and not run. `(NEW)` marks a
name that does not exist yet. F1 is the request for an item's main size, F2 the one for its automatic minimum, F3 the
one for its cross size, F4 the placing call. A **baseline row** is a row with `align-items: baseline`, a **centre row**
one with `align-items: center`. **T** is a block with one line of text, 20px high, baseline 15px below its top; **T2**
is the same at twice the size, 40 and 30. **I** is a centre row with `padding-bottom: 10px` that holds one empty block,
30px by 30px.

## §1. What changes

A flex container takes its items' baselines from their stored `LayoutBox`. Two of these boxes are not this call's
answer: an item with a stated cross size is not laid out before its box is read, and the container's own baseline is
the first item's stored position, a relative offset included, minus the container's origin. And four places decide by
four conditions whose baseline counts, one of them the sign of a number. After this unit:

- every baseline comes from the `LayoutOutcome` of a request this call sent, or is synthesized from sizes;
- items of one line share a baseline only if they have the same block flow direction (CSS Align 3 §9.2);
- one function works out a line, and three functions, which K2 (flex) calls too, answer the questions (§4.3);
- the height of a column's item is definite only where Flexbox §9.8 says so (§4.2).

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
- **D — One place for definiteness.** F3 and the placing input take the definiteness of an item's main size from one
  function.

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
| G × V | An item with `read_at_measuring` always finds its group, also at 0 or below. |
| G × C | Every item with a record has a group, so a first line with such an item has a shared baseline, whatever its direction (§4.4). |
| F × C | Which items get the request is `read_at_measuring` with a stated cross size. The request is recorded on the item, and F4 is left out by that record, not by a second condition. |
| C × D | The request is the placing input, definiteness included, so there is nothing F4 would add. |
| R × G, R × V, P × A, P × G, P × V, P × D, G × D, A × C, A × D, F × D, V × C, V × D | None. |

## §3. Spec coverage map

Section numbers and titles from `.claude/tools/webref coverage-map`, prose from `.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS FLEXBOX 1 §8.3 Cross-axis Alignment: the align-items and align-self properties | `baseline`: "the item with the largest distance between its baseline and its cross-start margin edge is placed flush against the cross-start edge of the line. If the item does not have a baseline in the necessary axis, then one is synthesized from the flex item’s border box" | horizontal main axis: built. Vertical: no answer has that axis (A) | `read_at_measuring` (NEW), `line_baselines` (NEW), `cross_align_offset` | ✗ (vertical main axis: the axis slot; `wrap-reverse`: `#11-row-flex-wrap-reverse-cross-start-alignment`) | yes |
| CSS FLEXBOX 1 §9.6 Cross-Axis Alignment | step 2: "Align all flex items along the cross-axis per align-self, if neither of the item’s cross-axis margins are auto" | an item with an auto cross margin does not participate | `read_at_measuring` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | step 2.1: "Collect all the flex items whose inline-axis is parallel to the main-axis, whose align-self is baseline, and whose cross-axis margins are both non-auto", then "sum these two values"; step 2.3: "the largest of the numbers found in the previous two steps and zero" | the two distances are signed; zero enters at step 2.3 only | `line_baselines` | ✗ (vertical main axis: the axis slot; step 4: `#11-flex-collapsed-item-strut-second-round`) | yes |
| CSS FLEXBOX 1 §8.5 Flex Container Baselines | main-axis set, steps 1, 3, 4, 5; cross-axis set, steps 1, 2 | horizontal writing mode: a row has the main-axis set, a column the cross-axis set. Vertical writing mode: the set is vertical (A) | `shared_baseline` (NEW), `sources` (NEW) | ✗ (main-axis step 2: the slot for last baselines, §8; vertical container: the axis slot) | yes |
| CSS FLEXBOX 1 §9.8 Definite and Indefinite Sizes | item 1: "If the flex container has a definite main size, then the post-flexing main sizes of its flex items are treated as definite"; item 2: "If a flex item’s flex basis is definite, then its post-flexing main size is also definite" | vertical main axis: built here. Horizontal: definite, as today | `main_is_definite` (NEW), `placing_input` (NEW), `layout_items_cross` | ✗ (cross sizes: `#11-flex-item-percentage-after-cross-size`) | yes |
| CSS SIZING 3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes | "a flex-basis in flex layout) that causes it to depend on the size of its contents, the box’s percentage is not resolved and instead behaves as auto" | for a height that is the item's block size. Else "the percentage is resolved against the containing block’s size" | `main_is_definite` | ✓ | yes |
| CSS ALIGN 3 §9.2 Baseline Alignment Grouping | compatible: "the same block flow direction and same baseline alignment preference", or "opposite block flow direction and opposite baseline alignment preference" | the first. The second cannot occur while every preference is `first` | `baseline_compatible` (NEW), `line_baselines` | ✗ (the second: `#11-last-baseline-alignment-missing`) | yes |
| CSS ALIGN 3 §9.3 Aligning Boxes by Baseline | step 3: "Position the aligned baseline-sharing group within the alignment container according to its fallback alignment" | each group from the edge of the line from which main measures | `cross_align_offset` | ✗ (§9) | yes |
| CSS ALIGN 3 §9.1 Determining the Baselines of a Box | "Each box, for a given axis, has potentially a first baseline set"; "synthesize the alphabetic baseline from the line-under line" | an item's answer is its formatter's; synthesis is from the bottom border edge | `FlexItem::baseline_or_synthesized` | ✗ (the clamp of a scroll container: its slot, §8) | yes |

**Breadth**: K=3 specs, M=9 entries (verified 2026-12-24 by `.claude/tools/webref coverage-map`). **Split decision**:
the breadth asks for no split. §7 splits by decision: a move of code, definiteness, which baseline is used, signed sums.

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

### §4.2 Definiteness of the main size

`main_is_definite(item, ctx)` (NEW) is called by F3 and by `placing_input`. Today F4 says that the height of every
column item is definite, and F3 says it by default (read). On a vertical main axis it holds if

1. the container's main size is definite (`ctx.main_reference` is `Some`): §9.8 item 1; or
2. the item's flex basis is definite (`resolve_flex_basis` returned a size): §9.8 item 2; or
3. the item is in a vertical writing mode: its height is its inline size, and Sizing §5.2.1 excludes only "a block-axis
   size" from resolving. Without this a page that is right on main would break.

On a horizontal main axis it holds always, as today. A note in Sizing §5.2.1 says that "children of flex items in both
axes do allow percentages to resolve"; it is not normative, and an `auto` column with a content basis is no case of
§9.8.

### §4.3 The per-line function and the three functions

In baseline.rs, but for `baseline_compatible`, which is in the block crate's helpers.rs, where grid can call it. Grid is
its next user (§8); this unit does not apply it there. None sends a request or reads a component.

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
pub(crate) fn shared_baseline(items: &[FlexItem], lines: &LineGeometry<'_>, ctx: &FlexContext) -> Option<f32>;  // (NEW)

/// The items the container's baseline can come from, in the order to ask, and the value if none has one.
pub(crate) fn sources(items: &[FlexItem], lines: &LineGeometry<'_>, ctx: &FlexContext) -> Sources;         // (NEW)
pub(crate) struct Sources { pub order: Vec<usize>, pub synthesized: Option<f32> }                          // (NEW)
```

`line_baselines` runs once per line, for every line. An item's distance is `baseline_or_synthesized`: its top margin,
the returned top border and padding, and its answer; or its bottom border edge. The collected items are those with
`read_at_measuring` in a horizontal writing mode; `cross_size` is the largest distance above plus the largest below,
both signed, or the largest outer cross size of the others, or zero, whichever is largest. Its result is kept in
`LineGeometry`, and the three uses are:

| Use | What it takes | Its own condition |
|---|---|---|
| line sizes, `compute_line_cross_sizes` | `cross_size` of each line | none |
| alignment, `cross_align_offset` | the shared baseline of the item's group minus the item's distance, for an item with `read_at_measuring`. Never negative, since the shared one is the largest. Any other item takes the arms of today | none besides `read_at_measuring` |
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

`sources` gets the edge from `item_placements`. A collapsed item is an item like any other, until its slot builds the
second round, which takes it off the list (row 24).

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
- **The rule.** `place_items` leaves an item's F4 out exactly when the container's own layout is a probe **and** the
  item has that record. A definitive layout sends every F4.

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

| Items | Main, depth 1, 4, 8 | FB-3, without the rule | FB-3 |
|---|---|---|---|
| height and flex basis stated: m = 0 | 1, 1, 1 | 2, 16, 256 | **2, 5, 9**: k + 1 |
| height stated, `width: auto`: m = 1, until PR 5 removes F1 | 2, 16, 256 | 3, 81, 6561 | **3, 31, 511**: under twice main |
| height `auto`, `width: auto`: F3 and F4 differ | 3, 81, 6561 | the same | the same; K2 (flex) |
| centre rows with height and flex basis stated: no item is read at measuring | 1, 1, 1 | the same | the same |

A chain that mixes the first and the last row has 1 plus the number of baseline rows above the box. The rule agrees
with K2's §5.4 rule 1 (the same request from the same function, once) and with its §7.2 (the same list of reads). K2-3
replaces it by leaving out every F4 under a probe.

## §5. The difference, page by page

All numbers derived. Every page is a first layout. "Outer" is a baseline row 400px wide with `height: auto`; its items
have `flex: 0 0 100px` and automatic minimums of zero (the initial value here, read), so F1 and F2 are not made. y is
the top of a border box and h a content height, from the outer container's content box.

**Right on main, and they stay so**

| # | Page | Rule | Main and after | PR of the test |
|---|---|---|---|---|
| 1 | outer: a column with `align-items: baseline` holding T2 and T; T | cross-axis set, step 1 | column y 0, T y 15, h 60 | FB-1 |
| 2 | outer: a `vertical-rl` item with `max-height: 40px` that holds T, no edges between; T | Align §9.1, block containers: the child's baseline | both y 0, h 40 | FB-1 |
| 3 | `display: flex; writing-mode: vertical-rl; flex-direction: column; align-items: baseline; width: 400px` with T and T2, both `horizontal-tb` | §8.3 on a horizontal main axis | y 15 and 0, h 40 | FB-1 |
| 4 | outer with `flex-wrap: wrap; width: 200px`: T, T2, T, T2 | §8.3 on each line | y 15, 0, 55, 40, h 80 | FB-1 |
| 5 | outer: `flex-direction: column-reverse` holding T and T2; T | step 1, "startmost" | column's baseline 55, T y 40, h 60 | FB-1 |
| 30 | outer: W (row 16); T | Align §9.2. On main W has a wrong number that happens to be T's; after FB-3 it has none | both y 0, h 60 | FB-1 |

Row 2 holds for texts of one size only: for others the two items stood on one baseline on main, and are two groups by
Align §9.2 (row 28; this corrects the second page of PM 3007). FB-3's PR text gives that reason for rows 21, 22, 28, 29,
33.

**Changed**

| # | Page | Rule | Main | After | PR | Test (NEW) |
|---|---|---|---|---|---|---|
| 6 | an `auto` column with one `auto` item that holds T with `height: 50%` | §9.8 items 1, 2 | T h 10 | 20 | FB-2 | `percentage_in_a_content_sized_column_item` |
| 7 | outer: an item with `height: 40px` that holds T; T | the item's baseline is its text's | T y 25, h 45: no box yet, so the bottom edge | T y 0, h 40 | FB-3 | `stated_cross_size_is_asked` |
| 8 | outer: a centre row holding T with `position: relative; top: 10px`; T | the offset moves no baseline | T y 10, h 30 | T y 0, h 20 | FB-3 | `relative_offset_does_not_move_the_baseline` |
| 9 | outer: a centre row holding an empty block 30px high, then T; T | main-axis step 3 | T y 15, h 35 | T y 5, h 30 | FB-3 | `first_item_with_a_baseline_set` |
| 10 | outer: I; T. And I as a column | step 4; cross-axis step 1 | T y 25, h 45 | T y 15, h 40 | FB-3 | `synthesized_read_by_a_flex_row` |
| 11 | outer: a block that holds I and T; T | Align §9.1: the first child that contributes a set | T y 40, h 60 | T y 15, h 60 | FB-3 | `synthesized_read_by_a_block` |
| 12 | outer: a block with one line that holds I as `inline-flex`; T | the same, through the line | T y 25, h 45 | T y 15, h 40 | FB-3 | `synthesized_read_by_a_line` |
| 13 | a table row, two cells with `vertical-align: baseline`: I; T | §8.5: a flex container gives a cell a baseline "just as a line box or table-row does" | T y 25, row 45 | T y 15, row 40 | FB-3 | `synthesized_read_by_a_cell` |
| 14 | a grid, `align-items: baseline`, two 100px columns: I; T | the item's baseline | T y 25, h 40 | T y 15, h 40 | FB-3 | `synthesized_read_by_a_grid` |
| 15 | outer: a baseline row, `padding-bottom: 10px`, one empty item 0 high; T | invariant V: a shared baseline of 0 | row y 5, h 20 | row y 15, h 25 | FB-3 | `zero_is_a_baseline` |
| 16 | outer: a block that holds W and T; T. W is a `vertical-rl` flex row holding a `horizontal-tb` T and an empty block 40px high | §8.5: W's set is vertical, so the block's baseline is that of its T | T y 0, h 80 | T y 60, h 80 | FB-3 | `vertical_container_has_no_horizontal_baseline` |
| 17 | outer: T with `margin-top: -30px`; T with `margin-top: -20px` | §8.3: the largest distance, −5, is flush | both y −15, own baseline 0 | both y −20, own baseline −5 | FB-4 | `negative_shared_baseline` |
| 18 | outer: a block with `max-height: 10px` that holds T, alone | step 2.1: 15 + (−5) | h 15 | 10 | FB-4 | `signed_sum_short_item` |
| 19 | outer: T with `margin-bottom: -10px`, alone; and as the second line under T | the same | h 15; 35 | 10; 30 | FB-4 | `signed_sum_negative_margin` |
| 20 | outer: T with `margin-bottom: -40px`; an empty block 10px high, `align-self: flex-start` | steps 2.1 to 2.3: −20, 10, 0 | h 15 | 10 | FB-4 | `signed_sum_beside_an_uncollected_item` |
| 21 | outer: an empty `vertical-rl` item 100px high; T | Align §9.2: two groups; §9.4: the first is not collected | T y 85, h 105 | T y 0, h 100 | FB-3 | `orthogonal_item_is_its_own_group` |
| 22 | row 2 with `padding-left: 10px` on the block in the vertical item | two groups | T y 10, h 40 | T y 0, h 40 | FB-3 | `edge_of_another_group_moves_nothing` |
| 28 | outer: a `vertical-rl` item, `max-height: 40px`, holding T2; T | two groups | T y 15, h 40 | T y 0, h 40 | FB-3 | `horizontal_and_vertical_are_two_groups` |
| 29 | outer: the item of row 28; a `vertical-lr` item, `max-height: 20px`, holding T | two groups | y 0, 15, h 40 | y 0, 0, h 40 | FB-3 | `opposite_block_flows_are_two_groups` |
| 31 | outer: the item of row 28; a `vertical-rl` item, `max-height: 40px`, holding T | one group, still aligned; §9.4: neither is collected | y 0, 15, h 55 | y 0, 15, h 40 | FB-3 | `vertical_group_is_not_collected` |
| 33 | outer: a baseline row holding the two items of row 28; T | §4.3: the row's own baseline is its horizontal group's | row y 0, T y 15, h 40 | both y 0, h 40 | FB-3 | `own_baseline_with_two_groups` |

With row 6, three controls stay at 50%: the column has `height: 100px` (T 10 high), the item has `flex: 0 0 60px` (30),
the item is in a vertical writing mode. Row 18 with `height: 10px` in place of `max-height` is 10 on main, 15 after
FB-3 and 10 after FB-4: main has no box to read there.

**Left, pinned at main's value** (tests in FB-3, each named after its slot)

| # | Page | Specification | Main | Receiver |
|---|---|---|---|---|
| 32 | outer: the vertical item of row 22; a `vertical-rl` item, `max-height: 20px`, holding T | second y 0 | second y 10 | axis slot |
| 23 | outer: a centre row holding a `vertical-rl` table with one empty cell, 40px wide, 10px high; T | row y 5, T y 0 | row y 0, T y 25 | axis slot |
| 24 | a centre row with T2, `visibility: collapse`, then T: its own baseline | 25 | 30 | `#11-flex-collapsed-item-strut-second-round` |
| 25 | `height: 60px; flex-wrap: wrap-reverse; align-items: baseline`: T, T2 | y 35, 20 by Flexbox §8.3 (§9) | y 15, 0 | `#11-row-flex-wrap-reverse-cross-start-alignment` |
| 26 | a column, `align-items: baseline`, two `vertical-rl` items with one line, 20px and 40px wide | x 10, 0 | x 0, 0 | axis slot |
| 27 | outer: a block with `overflow: hidden; max-height: 10px` that holds T; T | block y 5 | y 0 | the clamp slot |

## §6. Tests

| Test | Shows | Where | PR |
|---|---|---|---|
| the existing suites | no value moves outside §5 | — | each |
| rows 1 to 5, 30 | right before any change. Block and flex dispatch, as in tests/auto_main_size.rs | elidex-layout-flex, tests/baseline.rs | FB-1 |
| P-split | `item_placements` gives the position F4 had on main: row, column, both reverses, wrap, `wrap-reverse`, auto margins on each axis, each `justify-content` with positive and negative free space, rtl | elidex-layout-flex | FB-1 |
| row 6 and its controls | red first | elidex-layout | FB-2 |
| rows 7 to 16, 21 to 29, 31 to 33 | one fixture per row, through `layout_tree`; the first commit has them at main's values | elidex-layout, a new file | FB-3 |
| T-count | the first two rows of §4.4's count table at depths 1, 4 and 8, in layouts and not in time; the centre chain; a chain that alternates | elidex-layout, with `TRACK_CHILD` and `TRACK_TOTAL` | FB-3 |
| T-functions | the second table of §4.3, per container kind: a participating item first, later, on the second line only, with an auto cross margin, none; two groups, with and without one of the container's direction, on the first line and on the second; `order` reversed; both reverses; `wrap-reverse` | elidex-layout-flex | FB-3, FB-4 |
| T-groups | `baseline_compatible` over all pairs of the five writing modes: horizontal-tb; vertical-rl and sideways-rl; vertical-lr and sideways-lr | elidex-layout-block | FB-3 |
| T-edges | a table with collapsed borders beside T: distance from the returned edges | elidex-layout | FB-3 |
| T-no-stored | a baseline row laid out twice with an item's size changed between. And no production file of the crate names the component as a borrowed type: `&`, an optional `mut`, any path, `LayoutBox`; nor calls `layout_box_mut`. Control: the same matcher hits both forms main has, `get::<&LayoutBox>` and `get::<&elidex_plugin::LayoutBox>` | elidex-layout-flex | FB-3 |
| rows 17 to 20 | as above, red first | the file of FB-3 | FB-4 |

A test reads the baseline of its font from a T laid out alone and puts it in place of 15. Supported surface: Flexbox
§8.3, §8.5, §9.4 and §9.8 on the axes built here; no WPT subset before the WPT gate exists.

## §7. Pull requests, files and order

| PR | Content | Changes | Production / tests, lines (estimate) |
|---|---|---|---|
| **FB-1** | `item_placements`, `place_items`, `placing_input`, all in algo.rs; `position_items` calls the first two and keeps its signature. It keeps no outcome that nobody reads | nothing | 90 / 200 |
| **FB-2** | `main_is_definite`; two facts on `FlexItem`: the basis is definite, the item's writing mode. Closes `#11-column-flex-item-height-always-definite` | row 6 | 30 / 90 |
| **FB-3** | the functions of §4.3; outcomes kept; the one request and the rule of §4.4; both stored reads go. `baseline_compatible`, the groups, and with them which items are collected. `line_baselines` still counts a distance below 0 as 0 | rows 7 to 16, 21, 22, 28, 29, 31, 33 | 200 / 560 |
| **FB-4** | in `line_baselines` alone: signed distances | rows 17 to 20 | 15 / 90 |

Which items are collected is in FB-3 because it goes with the groups: a sum over items that no longer align with each
other is the size of nothing. If it came with FB-4, row 30 would go from h 60 to 65 and back, and row 21 would keep 105
in between.

**Order**: geometry PR 2 and the flexible lengths of §9.7 → A2a → FB-1 to FB-4 → the PR of
`#11-row-flex-wrap-reverse-cross-start-alignment`, by itself (PM 3014) → K2 (flex). PR 5 stands where the umbrella's
§10.1 has it, before this unit; the second row of §4.4's table is for the case that it lands later. The grid half of the
slot is another unit, before K2 (grid). FB-1 may run beside a unit with which it shares no file:

- **Geometry PR 2** (`layout-block-level-inline-geometry-pr2` at 2d9f778ea against its merge base 505c27e59): **none**.
  It changes helpers.rs, lib.rs and main_size.rs of the flex crate, and tests/mod.rs and block_level_inline.rs in
  elidex-layout. FB-1 is algo.rs and the flex crate's tests. FB-2 and FB-3 share helpers.rs and lib.rs with it, FB-3
  also the block crate's helpers.rs.
- **§9.7** (`#11-flex-flexible-lengths-not-by-spec-steps`, no code yet): **algo.rs**. Its function is
  `resolve_flexible_lengths` there; FB-1 changes others in the same file. So FB-1 comes after it.

The branch that lands second merges main. No file here is over 1000 lines (at the base: lib.rs 606, algo.rs 587).

## §8. Slots

- `#11-flex-grid-baseline-fallback-reads-stored-box`: FB-3 closes the flex half. To append: "Flex half closed by
  docs/plans/2026-12-flex-baselines.md, §4.3. The grid half also takes this: `item_baseline` uses an item's baseline as
  a distance on the x axis. Page: `display: grid; grid-template-columns: 100px; justify-items: baseline` with a 20px
  line (baseline 15) and a 40px line (30) below it: the first is at x 15 and should be at 0, since on that axis both are
  synthesized from the same edge (CSS Align 3 §9.1; derived). And it has one shared baseline per row and per column,
  where CSS Align 3 §9.2 has one per block flow direction: it takes `baseline_compatible` as its condition. Page:
  `display: grid; grid-template-columns: 100px 100px; align-items: baseline` with a `vertical-rl` item, `max-height:
  40px`, holding the 40px line, and the 20px line: the second is at y 15 and should be at 0 (derived)."
- `#11-column-flex-item-height-always-definite`: closed by FB-2, its first trigger; row 6 and its controls.
- `#11-flex-collapsed-item-strut-second-round`, to append: "A collapsed item is also aligned, and a source of the
  container's baseline: a centre row with a collapsed 40px line (baseline 30), then a 20px line (15), has its baseline
  at 30 and should have it at 25 (derived). The functions of docs/plans/2026-12-flex-baselines.md §4.3 need no change
  for it."
- `#11-row-flex-wrap-reverse-cross-start-alignment`, to append: "Baselines too: `height: 60px; flex-wrap: wrap-reverse;
  align-items: baseline` with a 20px line (15) and a 40px line (30) has them at y 15 and 0; measured from the
  cross-start edge, the bottom, they belong at 35 and 20 by Flexbox 1 §8.3 (derived); CSS Align 3 §9.3 can be read
  otherwise, see docs/plans/2026-12-flex-baselines.md §9." Its trigger is "FB-4 has landed" (PM 3014).
- The five column slots of #1192 whose trigger is a change to a cross size stay with PR 5.

> **New: `#11-baseline-answer-has-no-axis`** — Owner Layout, Re-eval-date 2027-02-28.
> **Defect** (CSS Align 3 §9.1: "Each box, for a given axis, has potentially a first baseline set"). A baseline answer
> is one number without an axis. (1) Blocks: `stack_block_children` in a vertical writing mode adds x edges to a child's
> y. Page: a baseline row with two `vertical-rl` items, each holding a `horizontal-tb` block with a 20px line (baseline
> 15), the first block with `padding-left: 10px`: the second item is 10px too low. (2) Tables and grids in a vertical
> writing mode answer a distance on x. Page: a centre row with a `vertical-rl` table, one empty cell 40px wide and 10px
> high, beside a 20px line in a baseline row: the line is at y 25 and should be at 0. (3) Flex aligns no item on a
> vertical main axis and answers "none" in a vertical writing mode. Page: a column with `align-items: baseline` and two
> `vertical-rl` items, one line of 20px and one of 40px: x 0 and 0, should be 10 and 0. All derived, not run. Why later:
> a second axis has to be answered by every formatter and asked for by every reader, and all pages known have a box in a
> vertical writing mode. Trigger: K2-1 of docs/plans/2026-12-k2-flex-plan.md has landed, which makes the answer one type
> at one place.

> **New: `#11-scroll-container-baseline-not-clamped`** — Owner Layout, Re-eval-date 2027-02-28.
> **Defect** (CSS Align 3 §9.1: "if the position of a scroll container’s first/last baseline is outside its border edge,
> that baseline’s position is clamped to the border edge"). No formatter clamps. Page: a baseline row with a block,
> `overflow: hidden; max-height: 10px`, that holds a 20px line (baseline 15), beside the same line: the block is at y 0
> and should be at 5 (derived, not run). Why later: it is one rule for all formatters, and a baseline has no single
> place of return until K2-1. Trigger: K2-1 of docs/plans/2026-12-k2-flex-plan.md has landed.

> **New: `#11-last-baseline-alignment-missing`** — Owner Layout, Re-eval-date 2027-02-28.
> **Gap** (CSS Align 3 §4.2, `[ first | last ]? && baseline`; Flexbox 1 §8.5, main-axis step 2). `AlignItems` and
> `AlignSelf` have `baseline` only, and no formatter answers a last baseline. Page: a row with `align-items: last
> baseline`, a block with one 20px line and a block with two: the first is at y 0 and should be at 20 (derived, not
> run). Why later: a new value and a second answer from every formatter; the declaration is dropped today, so no page is
> aligned by a wrong baseline. With it, boxes of opposite block flow direction and opposite preference share a baseline
> (CSS Align 3 §9.2): `baseline_compatible` then takes the preferences too. Trigger: a PR that adds the value to the
> properties, or one that gives the answer an axis.

## §9. Open question

**At which edge of the line does a group stand?** Flexbox §8.3 says "flush against the cross-start edge of the line"; PM
3020 says the same. Align §9.3 says by "its fallback alignment", which for a first baseline is "safe self-start" (§4.2):
the start side of the item, not of the container. Main measures from the top of the line, and this unit leaves that as
it is. The two readings differ in two cases, and **no changed row of §5 depends on them** (derived):

- An item in a vertical writing mode with `direction: rtl`, whose start side is the bottom. In outer, such an item 20px
  high beside T2: y 0 by Flexbox and after FB-3, 20 by Align (15 on main, by one shared baseline).
- `wrap-reverse`, where cross-start is the bottom and the start side of a horizontal item the top. Row 25: 35 and 20 by
  Flexbox, 15 and 0 by Align and on main.

Recommended: decide it before the PR of `#11-row-flex-wrap-reverse-cross-start-alignment`, which turns that edge. PM
3020's basis, that Align supersedes, would give self-start; then row 25 is right on main, and that slot's addition falls
away.

## §10. What was checked, and what was not

- **Read at 56f062894** (crates/layout as at the base): the flex crate's production files and tests/baseline.rs. **At
  121ac325d** (the base differs only in the flex crate and tests): `layout_block_inner`, `stack_block_children`,
  `dispatch_layout_child`, the packer's baseline, the table's row baselines, grid's `item_baseline` and fallback.
- **Specification**, by `.claude/tools/webref body`: css-flexbox-1 §1.2, §2, §8.3, §8.5, §9.4, §9.6, §9.8; css-align-3
  §1.1, §4.2, §9.1 to §9.3; css-sizing-3 §2 and §5.2.1; css-writing-modes-4 §3.2 (block flow direction of each value).
- **After the base**: #1215 (505c27e59) changes no line of the flex crate, and in the block crate only lines whose sole
  content is an empty inline box, which no page here has. Geometry PR 2 changes inline sizes in vertical writing modes,
  so rows 2, 3, 16, 21 to 23, 26 and 28 to 33 are to be run again after it lands.
- **Not read**: which existing tests pin a value of a changed row, beyond their names; A2a.
- **Not run**: any build, test or measurement. Every number of §4.4, §5 and §8 is derived.
