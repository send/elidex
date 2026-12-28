# Flex items are measured, not probed

Layout · per-PR plan of PR 5, draft 8, 2026-12-27 · under docs/plans/2026-12-intrinsic-contribution-producer.md
("the intrinsic umbrella", its unit PR 5, rows F and 7) and docs/plans/2026-12-layout-reuse-within-pass.md ("the
layout umbrella", its §5.1 and §6) · PM 4010 (what this plan must contain, and the order PR 5 → K2-1 → K2-2 → K2-3),
PM 2768, PM 4029 to 4053 (the measure is put right first; §7) · slots `#11-intrinsic-contribution-producer`, `#11-nested-flex-grid-items-laid-out-twice` · code read at
main 5fb8f3bbd

**Words.** "Read" is a fact taken from the source at 5fb8f3bbd. "Derived" is worked out from the code and a
specification, and not run. "Measured" is a number someone ran; its source is named. The driver ran
the pages of §13 on main 5fb8f3bbd; values called measured without a source are from that run. `(NEW)` marks a name that does not exist yet. F1 to F4, E1 to E9 and K2 are the layout umbrella's names
(§4.1, §5.3 and §6 there): F1 is the layout that finds an item's flex base size, F2 the one that finds its automatic
minimum, F3 the one that finds its cross size, F4 the one that places it.

Two words are this plan's. An **inline-main item** is a flex item whose own inline axis is the main axis of its
container: a horizontal item in a row, a vertical item in a column. A **block-main item** is one whose own block axis
is the main axis: a horizontal item in a column, a vertical item in a row. "Row" and "column" alone mean the
container's `flex-direction` in a horizontal writing mode.

Section numbers, titles and quoted sentences of a specification are from `.claude/tools/webref`. The steps of the
flex layout algorithm are cited by the specification's own numbers, which run through §9.2 to §9.6: §9.2 holds
steps 2 to 4 and §9.4 steps 7 to 11 (§9.8 item 4 says "see step 11"). `webref body` prints each list from 1, and
some comments in the flex crate count that way. The cases of §9.2 step 3 are cited as A to E, in the order of the
list. §9.7 has a list of its own.

## §1. What changes

A flex container lays an item out up to three times: F1, F3 and F4. F1 exists only to find one number, the flex
base size of an item whose flex basis is `auto` or `content`. On an item's inline axis that number is a max-content
size (CSS Flexbox 1 §9.2 step 3), which the intrinsic measure gives without a layout. Today F1 lays the item out at
the container's width instead. A block with `width: auto` fills what it is given, so the number F1 returns is the
container's width, and every such item starts flexing from there: two short links in a 300px row are 150px each.

After this unit:

- **An inline-main item is not laid out for its main sizes.** Its flex base size, its automatic minimum and its
  contribution come from one call of the measure (`content_sizes` in
  crates/layout/elidex-layout-block/src/intrinsic/mod.rs) and from its own style. The two links are as wide as their
  text.
- **A block-main item keeps one layout, F1, made at the item's cross size.** A block extent is not a number the
  measure has. F3 goes for such an item: its cross size is on its inline axis, and the measure gives it. The last
  1px layout, `block_axis_minimum` in crates/layout/elidex-layout-flex/src/helpers.rs, goes too.
- **The container's own min-content and max-content sizes read the item list that layout reads**, and follow CSS
  Flexbox 1 §9.9.1.1, §9.9.1.3, §9.9.2 and §9.9.3. `compute_flex_intrinsic` moves from elidex-layout-block to the
  flex crate.
- **A replaced item is sized by the replaced-size solver on both axes**, also from a definite cross size through its
  ratio (§9.2 step 3, case B).

So one layout of a container sends an item at most one measuring layout: F3 or F1, never both (§8). That is what
K2-3 needs. Row F of the intrinsic umbrella is this unit. "S1" of docs/plans/2026-12-grid-block-size.md, the
automatic minimum from the content sizes, was the first part of it and is on main (#1347).

**ECS check.** Nothing is added to an entity, and nothing is kept between two layouts of a container. What the
container learns about an item (its content sizes, its block extent) lives in a local of `collect_flex_items` and in
`FlexItem`, for one call of `layout_flex` or of the measure. The values are derivable, so they are derived each time.
Which rule sizes an item is read from two components that exist (`ComputedStyle`, and the natural size behind
`replaced_size`), not from a new marker.

### §1.1 Axes, and what covers each crossing

Six axes cross here. That is more than three, so the unit is several pull requests (§9); the last column names the one
that takes each crossing and the test that pins it (§10).

| Axis | Values |
|---|---|
| X1 the item's axis | inline-main; block-main |
| X2 the flex basis, §9.2 step 3 | A definite; B from the ratio; C under a min-content or max-content constraint; D infinite main space, inline axis parallel; E otherwise |
| X3 what the item is | block container; flex; grid; table; multicol; replaced with a ratio; replaced without (`<iframe>`, a control); `<button>` |
| X4 who asks | layout of the container; the container's own measure (min-content, max-content; single-line, multi-line) |
| X5 the item's cross size | stated; stretched and definite (§9.8 item 3); fit-content; stretched to a line not yet sized |
| X6 the container | row or column × horizontal or vertical writing mode |

| Crossing | Rule | PR | Test (all NEW) |
|---|---|---|---|
| X1 inline-main × X2 A | the basis; no measure for it | none (as main) | `a_definite_basis_asks_no_measure` |
| X1 inline-main × X2 C | the content size under that constraint | 5-B | `the_two_cases_of_the_ideal_algorithm` |
| X1 inline-main × X2 D, E | the max-content size of the content | 5-A | `a_row_item_starts_from_its_max_content_size` |
| X1 inline-main × X2 B | the cross size through the ratio | 5-D for the measure and the minimum, 5-A for the base size | `a_stretched_image_keeps_its_ratio` |
| X1 block-main × X2 A | the basis | none (as main) | `a_definite_basis_asks_no_measure` |
| X1 block-main × X2 E (D needs the item's inline axis on the main axis) | F1 at the item's cross size | 5-C | `a_column_item_is_measured_at_its_cross_size` |
| X1 block-main × X2 C | the content extent, from `measured` (§5.1) | 5-C; till then main's contribution | `a_block_main_item_has_three_numbers_in_the_measure` |
| X1 block-main × X2 B | the solver, no layout | 5-C | `a_replaced_item_is_never_probed` |
| X1 × X3 (eight kinds, both axes) | §4.3 | 5-A, 5-C; the ratio 5-D | `every_kind_of_item_has_its_base_size` (a `match` on `FormattingContext` with no wildcard arm names each fixture) |
| X1 block-main × X5 (four values) | §4.2 | 5-C | `the_cross_size_of_a_column_item` |
| X1 inline-main × X5 | unchanged: F3, or none for a stated size | none | `an_item_gets_at_most_one_measuring_probe` |
| X4 measure × X2 A, C | §5 | 5-B | `the_two_cases_of_the_ideal_algorithm`, `three_numbers_three_rules` |
| X4 measure × single-line, multi-line × main, cross | §5 | 5-B | `a_wrapped_container_has_these_sizes` |
| X4 layout × X4 measure, same list | §5.1 | 5-B | `the_measure_counts_the_items_layout_places` |
| X6 (four containers) × X1 | by the item's axis only | 5-A, 5-C | `the_item_axis_decides_in_every_writing_mode` |
| X1 × X4 × counts | §6 | 5-A, 5-C | `nested_rows_are_laid_out_this_often`, `one_measure_asks_each_item_once` |
| X1 × X5 × probes per layout | §8 | 5-C | `an_item_gets_at_most_one_measuring_probe` |
| X3 × a measure short of layout | §7 | 5-0a, 5-0b, 5-0c | the tests of those pull requests; `the_measure_covers_what_layout_places` |
| an inline-main item that is a flex container, or that is stretched to a known height × X3 | the measure knows its basis and its height first (§7, W6 and W7) | 5-D, 5-B | `the_measure_covers_what_layout_places` |
| X1 inline-main × an orthogonal box inside an atomic | §4.5 | 5-A | `an_orthogonal_box_in_an_atomic_is_counted`, `orthogonal_boxes_are_laid_out_this_often` |

### §1.2 Where the umbrellas and the code differ

The umbrellas were written before #1210, #1217, #1235, #1347, #1354, #1357, #1398, #1405, #1409, #1416 and #1426. The
code is the fact. Read at 5fb8f3bbd:

| The umbrellas say | The code |
|---|---|
| `compute_automatic_minimum` measures the automatic minimum by a layout at 1px (F2), and returns 0 for any overflow that is not `visible` | There is no such function. The minimum is computed in `collect_flex_items`. For an inline-main item it is `content_sizes(..).min_content` (#1347). For a block-main item on a vertical main axis it comes from the one layout of `measured` (crates/layout/elidex-layout-flex/src/main_size.rs). Only a block-main item on a horizontal main axis still gets a 1px layout, `block_axis_minimum`. The test of overflow is `allows_programmatic_scroll`, so `clip` keeps its minimum |
| F2 did not run at default styles, since the initial `min-width` was 0 | The initial value is `auto` since #1416. So every item is measured once per layout of its container already, for its minimum |
| The flex base size is split by row and column | The base size branches on `ctx.horizontal`, the physical axis; the minimum branches on `main_is_own_inline`, the item's axis. The two disagree for an item in an orthogonal writing mode. This plan uses the item's axis for both |
| `resolved_height` in `layout_flex`; `relayout_item_at_position`; `position_items` | `own_height` from `definite_content_size`; `placing_input`, `item_placements` and `place_items` (crates/layout/elidex-layout-flex/src/algo.rs) |
| In a column F3 stays for a stretched item | Since #1409 a stretched item of a single-line column with a known width has no F3 (`layout_items_cross`) |
| Row 7: the two gaps are exchanged in a vertical container | `layout_flex` gives the main axis `column-gap` for a row direction in every writing mode. It is right: 19px, the `column-gap`, between two items of a `row` container (measured). Nothing to change; that umbrella's row is corrected with this plan, and PR 5-A pins the page |
| §9.9.1.1 is all PR 5's to build | `max_content_size` (main_size.rs) already follows §9.9.1.1, for a vertical main axis only (#1210). PR 5-B uses it on both axes and for both sizes |
| K2's draft: `read_for_size` | `read_at_measuring` (crates/layout/elidex-layout-flex/src/baseline.rs) |
| A direct text run is an item after the text-item PR | That PR has not landed (`#11-direct-text-in-flex-and-grid-not-an-item` is open). `collect_flex_items` skips a child without a style; the measure counts the run |

## §2. Coupled invariants

- **L — One list.** Layout and the measure take a container's items from one function. The measure counts the boxes
  layout places, and no others (the intrinsic umbrella's invariant A, for flex).
- **N — One number per rule.** The flex base size (§9.2 step 3), the automatic minimum (§4.5) and the contribution
  (§9.9.3) are three numbers. Each comes from the item's content sizes and its own style by its own rule. None is
  got from another by clamping.
- **X — The item's axis decides.** Which rule sizes an item depends on whether the main axis is the item's inline
  axis. It does not depend on `flex-direction`, on the physical axis, or on the container's writing mode.
- **P — One probe.** One layout of a container sends an item at most one measuring layout: F3 for an inline-main
  item, F1 for a block-main item, none for a replaced item. The exceptions are named (§8).
- **Q — One measure.** One layout of a container asks for an item's content sizes at most once. One measure of a
  container asks for each item's at most once. So a measure visits each box below it once. **Exception**: below an item
  whose block extent the measure asks for: a block-main item of a row, an inline-main item of a column. Its probe needs the item's content sizes for the cross size, and the layout it makes measures
  again. Where the writing mode alternates by level each level doubles, on main and after K2 (§6). Receiver: the
  block-extent question of the intrinsic umbrella's PR 4.
- **S — Same box.** The box a probe or a measure sizes is the box that is then placed: the same cross size, the same
  definiteness of that size, the same percentage reference.

- **O — Orthogonal box inside an atomic.** A question that takes the place of a layout counts it by its extent; every other
  question counts it as 0, as on main (§4.5). It is the one input besides the space that can differ between two askers.

| Pair | Required intersection |
|---|---|
| L × N | The measure and layout compute the three numbers of an item by the same function, from the same style. They differ only in the space they pass (a definite main size, an infinite one, or a constraint: §9.2 step 3, case C) and in O. |
| L × O | An `inline-flex` container is measured with 0 for such a box, and its item then has the base size 30: the item overflows the container by 30, as the box does on main. Receiver: the intrinsic umbrella's PR 4. |
| N × O | One item is asked in one state, chosen before its first question (§4.5), so its three numbers never mix the two. |
| P × O | The orthogonal box is laid out by the measure, not by a request of the flex container: it is no probe of the item, and P holds. |
| Q × O | The item is still asked once. Below the orthogonal box the layout the measure makes measures again: with the exception of Q, the second place where a level can double; §4.5 has its count. |
| X × O | The state is chosen by what the question replaces (F1 or F3), so by the item's axis and basis, not by the kind of the box inside. |
| S × O | Where the state is "never mark" the item is as wide as its content is placed; where it is not, the item is narrower, as on main. |
| L × X | The list holds every item once, whatever its axis. The item's axis is a field of the item, set where the list is made, and read by layout and the measure alike. |
| L × P | The measure sends no F3. For a block-main item it calls `measured`, which sends the probe that main sends there through `orthogonal_extent`, under the same mark (`may_probe`). So the one list adds no probe. |
| L × Q | The measure collects the items once and computes the min-content and the max-content size from that one collection. It does not collect once per size. |
| L × S | A direct text run is in the measure's list and not in layout's, until the text-item PR. It is the one entry the two lists do not share; the shared function returns it as its own variant, and layout drops it at one named line. |
| N × X | For an inline-main item the three numbers come from one pair of content sizes. For a block-main item they come from one layout: its box is the base size, its content extent is the content size suggestion and the content of the contribution. |
| N × P | No number needs a second layout. The minimum of a block-main item is read from the F1 layout that gives its base size, not from a layout at 1px. |
| N × Q | The pair of content sizes is asked for once (a replaced item's cross size is a second question, with nothing below it) and serves all three numbers, and both constraints of case C. It is asked for only when one of the numbers needs it: an item with a definite basis and a stated minimum asks nothing. |
| N × S | The base size ignores the item's minimum and maximum (§9.2: "the item’s min and max main sizes are ignored"). The measure's content sizes already leave them out, and F1 is sent with `limits_by_parent` on the main axis. Both then get the limits from the same `AxisSizing`. |
| X × P | F1 is reachable only for a block-main item and F3 only for an inline-main item. An item's inline axis is either the main axis or the cross axis, so the two are exclusive by the field, not by a list of cases. |
| X × Q | An inline-main item is measured for its main sizes. A block-main item is measured for its cross size, and only if that is neither stated nor stretched to a known size. Either way it is one call. |
| X × S | The cross size of a block-main item is on its inline axis, which is definite once it is found. F1 and F4 both hand it down as a reference for percentages. On main F3 does and F4 does not. |
| P × Q | Removing F1 for inline-main items adds no measure: main already measures each such item once for its minimum. Removing F3 for a block-main item that is not stretched adds none either: main's F3 asks the entry for a fit, which is that measure. Two kinds of item are measured once where main measures them not at all: a block-main item stretched to a line not sized yet, and an inline-main item with an `auto` basis and a stated minimum. Each loses a layout for it. |
| P × S | F1 is made with the cross size that F4 will use, unless the item is stretched to a line whose size is not known yet. Then F1 is made at the fit-content size, which is the hypothetical cross size of §9.4 step 7, and the line is sized from it. |
| Q × S | The measure is given the percentage reference layout gives the item: the container's content box, and for an item with a definite cross size that size (§9.8 item 3). A replaced child with a percentage height then has the same width in both. |

## §3. Spec coverage map

Section numbers and titles are from `.claude/tools/webref coverage-map`, quoted prose from `.claude/tools/webref
body`. No specification says how often an item is laid out: P and Q are engine-defined.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS FLEXBOX 1 §9.2 Line Length Determination | step 3, case A: "If the item has a definite used flex basis, that’s the flex base size" | a length; a percentage of a definite main size | `resolve_flex_basis` (read, unchanged) | ✓ | yes |
| CSS FLEXBOX 1 §9.2 Line Length Determination | step 3, case B: "then the flex base size is calculated from its used cross size and the flex item’s aspect ratio" | a replaced item with a natural ratio and a definite cross size (stated, or stretched by §9.8 item 3); the `aspect-ratio` property is not in the engine | `collect_flex_items`; the solver through `content_sizes` (PR 5-D) | ✗ (`aspect-ratio`: `#11-aspect-ratio-automatic-minimum`) | yes |
| CSS FLEXBOX 1 §9.2 Line Length Determination | step 3, case C: "size the item under that constraint" | min-content; max-content. Reached from the container's measure only | the measure in the flex crate (PR 5-B) | ✓ | yes |
| CSS FLEXBOX 1 §9.2 Line Length Determination | step 3, case D: "The flex base size is the item’s max-content main size" | inline-main item, infinite main space | `collect_flex_items` (PR 5-A) | ✓ | yes |
| CSS FLEXBOX 1 §9.2 Line Length Determination | step 3, case E: "treating a value of content as max-content"; "use fit-content as the flex item’s cross size" | inline-main: the max-content size (PR 5-A). Block-main: a layout at the cross size (PR 5-C) | `collect_flex_items`; `measured` in main_size.rs | ✓ | yes |
| CSS FLEXBOX 1 §9.2 Line Length Determination | step 3, the hypothetical main size | clamped by the used minimum and maximum, floored at zero | `collect_flex_items` (read, unchanged) | ✓ | yes |
| CSS FLEXBOX 1 §7.2.3 The flex-basis property | "if that containing block’s size is indefinite, the used value for flex-basis is content" | a percentage basis, and a percentage main size under `auto`, in a container whose main size is indefinite | `resolve_flex_basis` (read, unchanged); the measure passes no main reference (PR 5-B) | ✗ (the sizing keywords: `#11-flex-basis-sizing-keywords`) | yes |
| CSS FLEXBOX 1 §4.5 Automatic Minimum Size of Flex Items | content size suggestion; specified size suggestion; "clamped by the maximum main size if it’s definite" | inline-main: from the content sizes (#1347, unchanged). Block-main: from the F1 layout (PR 5-C) | `collect_flex_items`; `block_axis_minimum` (deleted) | ✓ | yes |
| CSS FLEXBOX 1 §4.5 Automatic Minimum Size of Flex Items | transferred size suggestion; "For replaced elements: Use the smaller of the content size suggestion and the transferred size suggestion" | a replaced item with a ratio and a definite cross size | `collect_flex_items` (PR 5-D) | ✗ (as case B) | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | step 7, the hypothetical cross size: "treating auto as fit-content" | block-main: from the measure, no layout (PR 5-C). Inline-main: F3 (unchanged) | `layout_items_cross`; the cross size of §4.2 | ✗ (a percentage of the used main size: `#11-flex-item-cross-size-ignores-used-main-size`, NEW) | yes |
| CSS FLEXBOX 1 §9.7 Resolving Flexible Lengths | step 1, the sum of the hypothetical sizes against the container's size | a sum that equals the size but for rounding (§4.4) | `resolve_flexible_lengths` (PR 5-A) | ✓ | yes |
| CSS FLEXBOX 1 §9.8 Definite and Indefinite Sizes | item 3: "the automatic preferred outer cross size of any stretched flex items is the flex container’s inner cross size (clamped to the flex item’s min and max cross size) and is considered definite" | the cross size F1 is made at; the reference the measure gets | `collect_flex_items`, `placing_input` (PR 5-C, 5-D) | ✗ (item 4, the block axis: `#11-flex-item-percentage-after-cross-size`) | yes |
| CSS FLEXBOX 1 §9.9.1.1 Ideal Algorithm: Max-content Size and Min-content Single-line Size | steps 1 to 5; "Considering only non-collapsed flex items" | max-content; min-content of a single line; factors below 1 | `max_content_size` in main_size.rs, on both axes (PR 5-B) | ✓ | yes |
| CSS FLEXBOX 1 §9.9.1.3 Multi-line Min-content Algorithm | "the largest min-content contribution of all the non-collapsed flex items" | a wrapping container | the measure in the flex crate (PR 5-B) | ✓ | yes |
| CSS FLEXBOX 1 §9.9.2 Flex Container Intrinsic Cross Sizes | single-line: the largest contribution; "column multi-line flex container cross size" | single-line; multi-line column with every main size known; with one that needs a layout (not taken: §5.3) | the measure in the flex crate (PR 5-B) | ✗ (`#11-column-wrap-flex-cross-size-needs-block-extent`, NEW) | yes |
| CSS FLEXBOX 1 §9.9.3 Flex Item Intrinsic Size Contributions | "capped by the item’s flex base size if the item is not growable, floored by the item’s flex base size if the item is not shrinkable, and then further clamped by the item’s min/max main size" | min-content; max-content; growable or not; shrinkable or not | `main_contribution` in main_size.rs (PR 5-B) | ✓ | yes |
| CSS FLEXBOX 1 §4 Flex Items | a child text sequence is an anonymous flex item | counted by the measure, not placed by layout: unchanged | the item list of §5.1 | ✗ (`#11-direct-text-in-flex-and-grid-not-an-item`) | yes |
| CSS SIZING 3 §2.1 Auto Box Sizes | fit-content size: "clamp(min-content size, stretch-fit size, max-content size)"; "Otherwise, equal to the max-content size in that axis" | definite cross space; infinite cross space | `fit_inline_content` (read), called from the flex crate (PR 5-C) | ✓ | yes |
| CSS SIZING 3 §5.1 Intrinsic Sizes | the content sizes of a box | all; the shapes where the measure is short of layout are §7 | `content_sizes` (read; one parameter added in PR 5-D) | ✗ (§7) | yes |
| CSS SIZING 3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes | rules 1 to 4 for a percentage on the measured axis | a child with a percentage width inside an item; an item's percentage padding and margins under the measure | `own_sizing` (read, unchanged) | ✓ | yes |
| CSS WRITING MODES 4 §7.3.1 Available Space in Orthogonal Flows | the fallback constraint, "the smallest of" three sizes; the clamp is §7.3.2's and §7.3.3's | a block-main item in an orthogonal flow with no known cross space takes the engine's stand-in | `hypothetical_cross` (PR 5-C) | ✗ (`#11-orthogonal-flow-indefinite-available-space`) | yes |
| CSS GAPS 1 §2.1 Row and Column Gutters: the row-gap and column-gap properties | which gap lies on which axis | row 7 of the intrinsic umbrella: right on main by reading | `layout_flex` (read, unchanged; pinned) | ✓ | yes |
| CSS TABLES 3 §3.8.2 Computing Cell Measures | total horizontal border spacing: "times one plus the number of columns in the table" | separated borders; collapsed | `compute_table_intrinsic` (PR 5-0a, with §3.8.3 and §3.9.1) | ✗ (row T of the intrinsic umbrella: its PR 2) | yes |
| CSS TABLES 3 §3.9.3 Distribution algorithm | the sizing guesses; §3.9.3.2, the excess by the columns' measures | `table-layout: auto`, percentage columns included | the column widths of layout (PR 5-0a) | ✗ (the percentage of a cell that spans several columns: its PR 2) | yes |

**Breadth**: K=5 specs, M=24 entries (verified 2026-12-27 by `.claude/tools/webref coverage-map`, 17 sections).
**Split decision**: the breadth asks for a split, and so do the six axes of §1.1. The unit is the pull requests of
§9. No one of them touches more than nine rows.

### §3.1 User-input touch audit

- Page CSS controls every value here: `flex`, the sizing properties, `writing-mode`, the nesting depth. It controls
  the cost too. This unit lowers the cost of a nest of rows from 3 layouts per level to 2 (§6) and adds no measure.
- **Sizes.** A flex base size now comes from the content. `limit_base_size` (helpers.rs) still caps it at 2^26 px,
  so a huge content size cannot make the sums of §9.7 lose a pixel. On main `flex: 0 0 content` gives an item a base
  size of 1,000,000px (row 4b of §4.3); that goes.
- **Depth.** Every measure entry returns zero at `MAX_LAYOUT_DEPTH`, as on main. PR 5 adds no recursion that does
  not pass through `content_sizes` or the dispatch.
- **The ways from a measure into a layout** are `orthogonal_extent` and, in the flex measure in its place, `measured`; one
  test, `may_probe`, guards both (§5.1). PR 5-A opens the first for an orthogonal box inside
  an atomic when a flex container asks for an item's sizes (§4.5). The page controls how often such boxes nest; the
  count test of §4.5 holds the cost at or below main's.

## §4. The items in layout

### §4.1 An inline-main item (PR 5-A)

PR 5-B lands first and brings the cell below for the container's measure; layout keeps F1 until PR 5-A deletes it.
`collect_flex_items` keeps one cell per item, filled at the first need (the form `measured` has today):

```rust
/// What the container learns about the content of one item. Each part is asked for at most once
/// in one layout or one measure of the container.                                        // (NEW)
struct ItemContent {
    /// The content sizes on the item's inline axis: one call of `intrinsic::content_sizes`.
    sizes: Option<IntrinsicSizes>,
    /// For a block-main item: the layout at its cross size (F1).
    measured: Option<Measured>,
}
```

Field and type names are the PR's to settle. Three rules are fixed here.

1. **The flex base size.** If the basis resolves (`resolve_flex_basis`), it is the base size, as on main, and
   nothing is asked for it. Otherwise the base size is `sizes.max_content`: cases D and E of §9.2 step 3 both give
   the max-content size of an inline-main item. The measure gives the content box "as if its preferred size were
   auto, and it had no minimum or maximum" (the intrinsic umbrella §5.1), which is what the base size is: "the
   item’s min and max main sizes are ignored". So `flex-basis: content` no longer returns a stated `width`.
2. **The automatic minimum** is as on main since #1347: `sizes.min_content`, capped by the preferred and the maximum
   size. It reads the same cell, so the item is measured once for both numbers.
3. **The contribution** (`main_contribution`) reads `sizes.max_content` where it reads `measured(..).content` today.
   For an inline-main item that is on a vertical main axis only (a vertical item in a column), and it is what lets
   such an item lose its F1 too.

The call is `content_sizes(dom, child, ctx.item_basis().size, &env.deeper())`, the call the minimum makes today. The
reference is the container's content box, so a replaced child with a percentage height is as wide in the measure as
in layout.

**What goes.** For inline-main items, the `else` branch of the base size in `collect_flex_items` with its `LayoutInput::probe` at
`ctx.content_width` or at 1e6, and the use of `measured` for an inline-main item. `measured` and `Measured` stay,
for block-main items (§4.2); the branch itself stays for a block-main item on a horizontal main axis until 5-C moves it to
`measured`.

**F3 and F4 are not changed** in PR 5-A. An inline-main item with an `auto` cross size keeps F3 as its one probe.

### §4.2 A block-main item (PR 5-C)

The main size of a block-main item is a block extent. Only a layout gives it, so F1 stays, and it is the item's one
probe. Three things change.

**(a) Its cross size is found first, without a layout.** The cross axis is the item's inline axis. One function,
`hypothetical_cross` (NEW) in helpers.rs, gives the content-box size:

| The item's cross size | Value | Rule |
|---|---|---|
| stated | `preferred_cross`, as on main | CSS 2 §10.4 limits, already applied |
| `auto`, stretched, single-line container whose cross size is known | the container's inner cross size less the item's cross margins and edges, within its limits: `stretched_cross`, as #1409 computes it | Flexbox §9.8 item 3 |
| `auto` otherwise (not stretched, or stretched to a line that is not sized yet) | fit-content: `fit_inline_content` over `sizes`, with the container's known cross size as the available space; without one, the max-content size, or in an orthogonal flow the stand-in below | Flexbox §9.2 step 3 case E and §9.4 step 7; CSS Sizing 3 §2.1 |

`fit_inline_content` (crates/layout/elidex-layout-block/src/block/sizing.rs) is the function the entry calls for a
fit today (`shrink_to_fit_input`), so the value is the one F3 returns on main for an item that is not stretched and
not replaced (derived: F3 asks `FitTarget::FitContent`, the entry measures and assigns the result, and the formatter
uses the assigned size). For a stretched item of a multi-line container main's F3 asks for no fit, and the item
fills the container; the hypothetical size is now the fit-content one, as §9.4 says. That closes
`#11-column-flex-wrap-stretched-item-hypothetical-size`. A second difference: where a vertical container does not know its
height, the entry fits a vertical item into 0, its min-content size, and `hypothetical_cross` gives the max-content
size, as CSS Sizing 3 says for an indefinite space (read, no page run). PR 5-C's first test looks for a page; if there is one it
becomes a row of §4.3.

**One fit.** This supersedes the layout umbrella's §5.1 (a), which had F1 ask the entry for `FitTarget::FitContent`: the
container needs the number before F1, for the stretch and for the line. `fit_inline_content` stays the one rule. After 5-C
nothing sends `FitTarget::FitContent`: a replaced item gets both its sizes from the solver, without F1 or F3. 5-C deletes the variant and
the entry's branch for it.

**(b) F1 is made at that cross size.** `measured` sends one layout with the cross size assigned and its origin
`SizeOrigin::Definite`, and `limits_by_parent` on the main axis as today. It no longer lays the item out at
`ctx.content_width`. It serves both physical axes: the fields it reads are picked by `ctx.horizontal`. From the one
outcome:

- the base size is the box's main size, or for `flex-basis: content` the content extent
  (`natural_block_size`), so that a stated height is not the base size. Where the formatter reports no content
  extent the box's size stands in, as on main (`#11-layout-outcome-without-content-size`);
- the content size suggestion and the content of the contribution are the content extent, as on main for a vertical
  main axis.

`block_axis_minimum` is deleted: a vertical item in a row takes the same path. That closes
`#11-flex-automatic-minimum-measured-at-1px` and `#11-column-flex-base-size-at-fit-content-width`.

**(c) F3 is not sent.** `layout_items_cross` sets `final_cross` from `hypothetical_cross` for every block-main item.
The branch that remains in it is for inline-main items. An item whose baseline the container reads at measuring
(`read_at_measuring`) gets the request the flex baseline fix gives an item with a stated cross size, as built: one
layout with `placing_input`, recorded in `asked_main`.

**A replaced item** goes in one of two orders. If its cross size is definite before flexing (stated, or the second row of (a)), that
size comes first and gives the base size through the ratio: case B of §9.2 step 3 (row 24). Otherwise its cross size follows its used main size, so it is asked for after flexing, where
main sends F3 with `final_main` assigned: the solver gives it with the used main size as the other axis's size, on either main axis.
`content_sizes` answers on the box's own inline axis only, so this is a call of `replaced_content_size` (NEW), a public function of elidex-layout-block over
`used_replaced_size`: one physical axis, the other one fixed or not. PR 5-D adds it; §5.3 and F1's place in a column use it too. It is the item's second question to the measure, and a replaced
box has nothing below it to multiply. Page: a column `height: 200px; align-items: flex-start` > an `<img>` of natural size 60×30 with
`flex: 1` is 400 wide, as F3 gives on main (derived). A `<button>`, which has no ratio, keeps its natural width.

This supersedes the layout umbrella's §5.1 (b), which keeps F3 "at the used main size" for a replaced item, an orthogonal flow, a wrapped column
container and a multicol. For the first the solver answers; the other three get their inline size from
`content_sizes` before F1, as main's fit does today.

**The same box in F1 and F4 (invariant S).** `placing_input` hands a cross size down as `SizeOrigin::Content` unless
the item is stretched or has a stated cross size. On the item's inline axis that is wrong: an inline size is definite
once it is found, and CSS Sizing 3 §5.2.1 says of a percentage in a box sized by its content, "The percentage is
honored as usual, however, during the actual sizing of the box itself". PR 5-C makes the origin `Definite` where the
cross axis is the item's inline axis. Then F1, which finds the height, and F4, which places, resolve a child's
percentage padding against the same width. This is the inline-axis half of
`#11-flex-item-percentage-after-cross-size`. The other half, the height of an item that is not stretched in a row
(§9.8 item 4), is not touched.

**An orthogonal flow.** A vertical item in a row with an `auto` height and no known cross size of the container has no
available inline space. CSS Writing Modes 4 §7.3.1 puts a constraint in its place. The engine has one stand-in for it
today, the containing block's width (`layout_block_inner`, `available_height().unwrap_or(containing_width)`), and
`hypothetical_cross` takes the same, through the same function: `used_inline_size`
(crates/layout/elidex-layout-block/src/block/children/helpers.rs) becomes public, and `hypothetical_cross` keeps no copy of it. The item is
fit-content into that width. So F1, F4 and every other box in such a flow see one
number, and `#11-orthogonal-flow-indefinite-available-space` puts the specification's in all of them at once. The entry's own fit (`shrink_to_fit_input`) has another
stand-in, the percentage reference or 0; it stays for atomics, and the slot's append names it. Row 7b shows the difference that is left.

**A percentage below the item.** §9.4 step 7 lays the item out "with the used main size". `hypothetical_cross` is found
before the main size, so a percentage height inside a flexed column item does not count for its cross size. Page: a
column `height: 200px; align-items: flex-start` > an item `flex: 1` > `<img style="height:100%">` of natural size 60×30:
60 wide on main and after, 400 by the specification (derived). Receiver: the new slot
`#11-flex-item-cross-size-ignores-used-main-size` (§11).

### §4.3 Every shape whose value changes

R is `<div style="display:flex; width:300px">`. `ib(W)` is an inline-block W wide and 10 high; a line can break
between two of them. An item is a `<div>` with all sizes `auto`, `flex: 0 1 auto` and `min-width: auto` unless the
row says otherwise. Values are content-box sizes in px. "Main" is measured at 5fb8f3bbd but
for rows 3a, 3b, 8, 17 and 23, which are derived (§13). "=" marks a control: no change.

| # | Page | Main | After | Rule | PR |
|---|---|---|---|---|---|
| 1 | R > two items, each holding `ib(40)` | 150, 150 | 40, 40 | §9.2 step 3 E: max-content | 5-A |
| 2 | the same with `gap: 20px` | 140, 140 | 40, 40 | the same | 5-A |
| 3a | R > `<img>` of natural size 60×30; the same with `height: 15px` | 60; 30 | = | the solver answers F1 on main and the measure after | — |
| 3b | R > that image with `flex-basis: content; width: 20px` | 20 | 60 | E: `content` is max-content, the natural width | 5-A |
| 4a | R > an item `flex: 0 1 content; width: 100px` holding three `ib(20)` | 100 | 60 | E; the intrinsic umbrella's "three numbers" | 5-A |
| 4b | R > an item `flex: 0 0 content` holding three `ib(20)` | 1,000,000 (the layout at 1e6; the item does not shrink) | 60 | E | 5-A |
| 5 | R > an item `flex-basis: 80px`, an item `width: 50%` | 80, 150 | = | A | — |
| 6 | a column 300 wide > an item `writing-mode: vertical-rl` holding three boxes 20×40 | 300 high | 120 high | D: "the item’s max-content main size" | 5-A |
| 7a | R > that vertical item (block-main), three boxes | 60 wide, 60 high | 20 wide, 120 high | E: "use fit-content as the flex item’s cross size"; the space is 300, above the max-content size | 5-C |
| 7b | the same with ten boxes | 200 wide, 200 high | 40 wide, 300 high (two lines). By the specification 20 wide, 400 high | the same, with the engine's stand-in for the constraint (§4.2) | 5-C |
| 7c | R with `height: 100px` > that item, ten boxes | 200 wide, 100 high | 100 wide, 100 high | §9.8 item 3: F1 at the stretched height | 5-C |
| 8 | R with `height: 100px` > the image of 3a, stretched | 60×100 | 200×100 | B, with §9.8 item 3; in 5-D by its automatic minimum, in 5-A by its base size too | 5-D |
| 9 | R > an item `display: flex` holding two items with `ib(40)` | 300 | 80 | E; the item's content is §5 | 5-A |
| 10 | R > a table with two 40px cells and `border-spacing: 10px` | 300 | 110 (90 without PR 5-0a) | E; CSS Tables 3 §3.8.2 | 5-0a, 5-A |
| 11 | R > a grid with `grid-template-columns: 40px 60px` | 300 | 100 | E | 5-A |
| 12 | R > an item with `column-count: 2; column-gap: 0` holding four `ib(50)` | 300 | 300: base size 400 (two columns of 200), shrunk to the container; its minimum is 100 | E, then §9.7; §7 W4 | 5-0c, 5-A |
| 13 | R > an item > `<div style="width:50%">` > a 100px box | item 300, child 150 | item 100, child 50 | CSS Sizing 3 §5.2.1 rule 1, then "the contents might thus overflow or underflow the containing block" | 5-A |
| 14 | R > an item holding two `ib(50)`, an item holding eight | 150, 150 | 60, 240 | E, then §9.7: they shrink by their base sizes 100 and 400 | 5-A |
| 15 | R > an item holding a 40px `float: left` box and a 60px `float: right` box | 300 | 100 (60 without PR 5-0b) | E; §7 | 5-0b, 5-A |
| 16 | R > an item > an inline-block > a `vertical-rl` block > a 10×10 box | 300 | 10 | E; §4.5 | 5-A |
| 17 | R > `<button>` with its default `display`, without padding or border; a text `<input>` likewise | 54; 173 | = | sized from the natural size on both sides; `#11-button-layout` | — |
| 18 | `width: max-content`, `flex-basis: min-content` and the like | not parsed | not parsed | `#11-flex-basis-sizing-keywords` | — |
| 19 | the `aspect-ratio` property | not in the engine | not in the engine | `#11-aspect-ratio-automatic-minimum` | — |
| 20 | a text run directly in R | no item | no item | `#11-direct-text-in-flex-and-grid-not-an-item` | — |
| 21 | a column with `align-items: center` > an item > an empty child with `padding-top: 10%` | 120 high in a 1200px column (measured, the slot) | 0 | E: F1 at the fit-content width, which is 0 | 5-C |
| 22 | a column, `flex-wrap: wrap`, 20 high > an item with a 100px child, then a 200px item | second line at x 1200 (measured, the slot) | at x 550: lines of 100 and 200, each stretched by 450 (`align-content: normal`) | §9.4 step 7: the hypothetical cross size is fit-content | 5-C |
| 23 | a column > an item `height: 50px; flex-basis: content` holding 80px of content | 50 | 80 | E: the content, not the stated height | 5-C |
| 24 | a column 300 wide > the image of 3a, stretched (the default) | 300×30 (derived) | 300×150 | B, with §9.8 item 3 | 5-C |

Rows 3a, 5 and 17 show what does not move: an item with a definite basis, and a replaced item with an `auto` basis.
For those F1 already returns what the measure returns (read: F1 sends `limits_by_parent`, and the solver then
ignores the main axis's limits as it does for the measure's `ContentAxis`).

**A child with a percentage** (row 13) is the one row where the specification's value can look worse than main's.
It is the specification's: the item is sized from its content with the percentage taken as `auto`, and the child is
then half of that.

### §4.4 An item at exactly its max-content size (PR 5-A)

After PR 5-A a container that is fitted to its content holds items whose base sizes add up to its own size. The
container's size is that sum rounded to `f32`; §9.7 step 1 compares the exact sum with it (`resolve_flexible_lengths`
adds in `f64`). If rounding leaves the sum above the size, the items shrink by a fraction of a pixel, and an item
that is narrower than its max-content size by any amount can break a line. On main this cannot be seen: an item in
such a container never has its max-content size.

`build_line_ranges` already has the tolerance for the same sum ("A container of the size of its items has that sum
rounded once to `f32`, which is less than this tolerance"). PR 5-A moves it into one function, `main_fits` (NEW) in
flexible_lengths.rs, and §9.7 step 1 reads it too: a sum within the tolerance of the container's size neither grows
nor shrinks, and each item keeps its hypothetical size bit for bit. It is engine-defined (a rounding rule; the
specification has real numbers). Test: `items_of_a_fitted_container_keep_their_sizes` (NEW), seven items of 33px
with `gap: 0.3px` in an `inline-flex` container (232.8 wide, every item 33 on main).

### §4.5 An orthogonal box inside an atomic (PR 5-A)

The measure of a block container marks the atomics of an inline run "no probe" (`deeper_without_probes`), and under
the mark `orthogonal_extent` returns 0. So R > an item > an inline-block > a `vertical-rl` block > a 30px box would
get a base size of 0. Measured on main with an `inline-block` in the item's place: it is 0 wide, its content
overflows by 30px, and the next box lies at x 0, on top of it. With `overflow: hidden` the content is clipped away
(derived from the width). The row item of main is 264.7px wide.

So a question that takes the place of a layout asks without the mark. `LayoutEnv::no_probe` becomes a value of three
states (NEW): as today (the walk marks the atomics of a run), never mark, marked. PR 5-0a builds it, for the content of a
table cell. In flex, "never mark" is for two questions of a layout: the content sizes of an inline-main item whose base size needs
them (in the place of F1), and those of a block-main item whose cross size needs them (in the place of F3, PR 5-C). The base
size, the automatic minimum and the fit-content cross size are then the box's extent, 30.

- **Who sets it.** `collect_flex_items`, for each question: it alone knows whether the question takes the place of a layout.
  It does so only if its `ItemSpace` says that a layout asks. The container's own measure (§5) hands down the state it was asked
  with. So a marked question stays marked, and an `inline-block` keeps main's 0 for itself. `deeper()` carries the
  state; a layout starts from "as today" (`from_input`).
- **An item is asked in one state.** It is "never mark" if main lays the item out for a number of its content: a basis that does not resolve (`auto` with a stated main size
  does), or a container that takes its main size from the items' contributions on a vertical axis
  (`needs_content_height`), or, from 5-C, a block-main item whose cross size needs its content sizes. For every other item, `flex: 1` in a row above all, main asks only the measure, for the minimum. That question
  stays as today, and the minimum does not count such a box, as on main. Without this the count below
  would be above main's. Receiver: the intrinsic umbrella's PR 4.
- **Cost.** The measure lays the orthogonal box out once, in the place of a layout of the whole item. In d nested rows of
  items whose basis does not resolve and such a box innermost, that is 2^d layouts by F3 and F4 and 2^d − 1 by the measures: 2^(d+1) − 1 against
  3^d on main, equal at depth 1 and below it from depth 2. In rows of `flex: 1` items it is main's 2^d (derived). Where rows and
  orthogonal boxes alternate, each probe starts measures of its own; that count is not derived. The test
  `orthogonal_boxes_are_laid_out_this_often` (NEW) runs the three nests at depth 1 to 4 against main's numbers, taken before the
  change. A number above main's stops the PR.
- **No stored value mixes the two answers.** The measure keeps nothing between two calls (read: no cache in
  crates/layout/elidex-layout-block/src/intrinsic; the intrinsic umbrella §10.1 D5). A later cache has this state in
  its key.
- **Nothing of the probe stays.** The layout is a `LayoutInput::probe`, which writes no fragment; F4 lays the item out again, a
  collapsed one by `place_collapsed`; and a box that only a probe reached is removed before paint, hit test and
  script reads (`sweep_output`, crates/core/elidex-ecs/src/dom/layout_output.rs). The test compares each box and the fragments of such a page with those of the same page laid
  out a second time, and paints and hit-tests the innermost box.

## §5. The container's own sizes (PR 5-B)

### §5.1 One list, one function per item

Today the measure and layout each walk the children. `compute_flex_intrinsic`
(crates/layout/elidex-layout-block/src/intrinsic/block.rs) asks every child for its contribution by the box rule and
adds them. It reads no `flex-basis`, no flex factor and no automatic minimum.

After PR 5-B:

- **The list.** One function in elidex-layout-block, `item_children` (NEW), beside `is_container_item` and
  `text_sequence_has_content`, turns a child list into the items: an
  element that `is_container_item` accepts, or a run of adjacent text nodes that
  `text_sequence_has_content` accepts. Both callers give it `composed_children_flat`, not the
  question's filtered children: an absolutely positioned element or a comment between two text nodes must part or
  join the runs in both alike. Layout drops the text runs at one line that names
  `#11-direct-text-in-flex-and-grid-not-an-item`; the measure sizes them with the inline measure, as today.
  It is the one grouping rule of the intrinsic umbrella §6.4: the grid crate and the painter take it up in the text-item PR.
- **The numbers.** The measure builds its items with `collect_flex_items`, the function layout uses. The sort by `order`,
  today in `layout_flex`, moves into it, so that both break the same lines. What that
  function reads of the container goes into one value, `ItemSpace` (NEW): the main axis, the percentage references,
  the main space, what §4.2 needs of the cross axis, and whether the asker is a layout (§4.5). The gaps by axis
  and `ContainerSizing` are derived in `layout_flex` today; each becomes one function that both askers call. `FlexContext` holds one; the measure builds one from the
  `ContentQuestion` alone. So the measure cannot read a field that only a layout has, and that is a type, not a
  review rule. **Which axis is asked decides what is collected.** On the main axis (a row container) the three numbers.
  On the cross axis (a column container) the item's one question is its cross contribution; only a
  container that can wrap also collects the main sizes §5.3 needs for lines, where they need no layout.
- **The main space** is an enum, `MainSpace` (NEW): a definite size, an infinite one, or "both constraints". Under
  the last (case C of §9.2 step 3) an item whose basis does not resolve has two base sizes, its min-content and its
  max-content size, both from the one pair of content sizes. A percentage basis or main size has no reference under
  a constraint, so it is `content` (§7.2.3) and its padding and margins are zero (CSS Sizing 3 §5.2.1 rule 4).
- **Where it lives.** `compute_flex_intrinsic` moves to a new file intrinsic.rs of the flex crate (the intrinsic
  umbrella §5.2, point 3). The orchestrator's `content_sizes_by_context`
  (crates/layout/elidex-layout/src/intrinsic/mod.rs) calls it there. `collect_child_intrinsic_sizes` is deleted.
  `child_reference` becomes a public method of `ContentQuestion`, and a run of text without atomics gets one public
  function over `run_content_sizes`; neither is copied.
- **A block-main item under the measure** has the same three numbers by the same rules and by the same function,
  `measured` (§4.2 (b)): one probe at the item's `hypothetical_cross`, its rules for a percentage height, for the limits and for
  a formatter that reports no content extent. Main's flex measure reaches the same probe through `orthogonal_extent`,
  which stays as it is for the other formatters. `measured` obeys the same mark: a method of `LayoutEnv`, `may_probe` (NEW),
  is the one test, read by both; where it says no, the content extent is 0, as on main. So in an `inline-flex` row
  `height: 100px` the item of row 7c is 100 wide in the measure and in layout (main probes at the max-content height
  and gives 20). Example: an `inline-flex` row > a `vertical-rl` item `flex: 0 0 100px` holding 20px of columns: 100,
  where the bare extent would say 20. This is PR 5-C's. PR 5-B, which lands first, takes the item's contribution from
  `intrinsic_contribution`, as main does, for each of the three numbers that its basis does not give.

### §5.2 The main axis: §9.9.1.1, §9.9.1.3, §9.9.3

A row container is measured on its main axis. `max_content_size` (main_size.rs) is the numbered algorithm of
§9.9.1.1 already. It gains the second size: "The min-content main size of a single-line flex container is calculated
identically to the max-content main size, except that the flex items’ min-content contributions are used instead of
their max-content contributions." For a multi-line container the min-content size is §9.9.1.3's largest min-content
contribution. Collapsed items are left out of all three ("Considering only non-collapsed flex items").

`main_contribution` becomes §9.9.3 for both sizes: the larger of the outer content size and the outer preferred
size, "capped by the item’s flex base size if the item is not growable, floored by the item’s flex base size if the
item is not shrinkable, and then further clamped by the item’s min/max main size".

### §5.3 The cross axis: §9.9.2

A column container is measured on its cross axis.

- A collapsed item counts here: §9.9.2 says "of its flex items", and only §9.9.1 leaves collapsed ones out.
- **Single-line**: "the largest min-content contribution/max-content contribution (respectively) of its flex items".
  That is `intrinsic_contribution` per item, as on main. Gaps on the main axis do not count.
- **Multi-line column, min-content**: "the largest min-content contribution among all of its flex items".
- **Multi-line column, max-content**: "the sum of the flex line cross sizes resulting from sizing the flex container
  under a cross-axis max-content constraint, using the largest max-content cross-size contribution among the flex
  items as the available space in the cross axis for each of the flex items during layout". Lines need every item's hypothetical main size and the container's main size. An item's is
  known without a layout if it is replaced (the solver), if it is inline-main (its content sizes), or if its basis is definite and its minimum needs no content: a stated minimum, a scroll
  container, or a definite preferred or maximum size at or below the basis, which caps the content size suggestion
  (§4.5). If all are known, the container's main size is its stated one, or their sum with the gaps within its
  limits, as in layout (`ContainerSizing`). The items are then broken into lines by `build_line_ranges`, each line is
  as wide as its largest max-content contribution, and the sizes and the cross gaps are added.
- **Not taken**: a multi-line column that can wrap (a stated or maximum main size) with a block-main item that is not
  replaced and whose main size, by its basis or by its minimum, needs a layout. The probe
  such an item would need is for its main size, one more for the item in one measure (invariant Q). Until its PR 4 builds the block-extent question, such a
  container is measured as single-line, which is main's value. Receiver: the new slot
  `#11-column-wrap-flex-cross-size-needs-block-extent` (§11).

### §5.4 The shapes

F is `<div style="display:inline-flex">` with the row's declarations; its content sizes are min-content /
max-content. The items hold `ib` boxes as in §4.3.

| # | Page | Main | After | Rule |
|---|---|---|---|---|
| M1 | F with `gap: 10px` > items holding `ib(40)`, `ib(60)` | 110 / 110 | = | §9.9.1.1: no item flexes |
| M2 | F > one item `flex: G 1 100px` holding four `ib(50)`: G = 0; 1; 0.5 | 50 / 200 for each | 50 / 100; 50 / 200; 50 / 150 | §9.9.1.1 and its example: "100px wide", "200px wide", "150px wide" |
| M3 | F > two items `flex: 1 1 0px` holding `ib(40)`, `ib(60)` | 100 / 100 | 120 / 120 | §9.9.1.1 steps 1 to 4: the larger fraction, 60, for both |
| M4 | F > the same with `flex-basis: 0%` | 100 / 100 | = | §7.2.3: the basis is `content`; then no item flexes |
| M5 | F with `flex-wrap: wrap; gap: 10px` > items of M1 | 60 / 110 | = | §9.9.1.3; §9.9.1.1 |
| M6 | F with `flex-direction: column; gap: 10px` > items of M1 | 60 / 60 | = | §9.9.2, single-line |
| M7 | F with `flex-direction: column; flex-wrap: wrap; height: 20px` > two items 20×20 | 20 / 20 | 20 / 40 | §9.9.2, multi-line column |
| M7a | M7 with `max-height: 20px` in place of `height` | 20 / 20 (derived) | 20 / 40 | the same, the main size within its limits |
| M7b | F with `flex-direction: column; flex-wrap: wrap; height: 100px` > two items `flex: 0 0 20px` holding a 20×80 box | 20 / 20 (derived) | = | by §9.9.2 40: each minimum is 80. Not taken (§5.3) |
| M7c | F with `flex-direction: column; flex-wrap: wrap; height: 100px` > items 20 wide, `min-height: 0`, `flex: 0 0` 60px, 60px, 40px, 40px with `order` 0, 2, 1, 3 | 20 / 20 (derived) | 20 / 40 | lines are broken in `order` (§5.4 of the specification); without the sort 60 |
| M7d | M7 with two `<img>` 20×20 in place of the items | 20 / 20 (derived) | 20 / 40 | `replaced_content_size` gives their heights |
| M8 | F > an item with `visibility: collapse` holding `ib(40)`, an item holding `ib(60)` | 100 / 100 | 60 / 60 | §9.9.1.1: "Considering only non-collapsed flex items" |
| M8a | F with `height: 100px` > `<img style="height:50%">` of natural size 60×30 | 60 / 60 (derived) | 100 / 100 | the measure passes the container's height as the reference (invariant Q × S) |
| M8b | F > an item holding `ib(40)`, an item `flex: 0 1 200px` holding `ib(60)` | 100 (derived) | 240; in layout 40 and 200 after 5-A | §9.9.1.1; §7 |
| M9 | F > an item `flex: 1 1 content; width: 100px` holding three `ib(20)` | 100 / 100 | = | §9.9.3: the preferred size is the larger. In layout its base size is 60 and its minimum 20 (row 4a) |
| M10 | F > a text run and an item | the run counts | = | the run is an item of the measure (§5.1) |

M2 and M9 are the tests the intrinsic umbrella's §8 asks for: the two cases the algorithm is designed for, and
"three numbers, three rules". Only §9.9.1.1 is built (the intrinsic umbrella §10.1 D8).

## §6. Counts

**Layouts.** Take d nested containers with one item each, all sizes `auto`, and count the content layouts of the
innermost box. Let f be the number of measuring layouts one layout of a container sends its item. Every layout of a
container, a probe or not, sends them and then F4. So

    L(0) = 1,   L(k) = (f + 1) · L(k − 1)   →   L(d) = (f + 1)^d

After K2-3 a probe does not send F4: p(k) = p(k − 1) + f probes and one definitive layout (the layout umbrella §1).

**Measures.** Let c be the number of times one layout of a container asks for its item's content sizes, and m the
number of times one measure of a container asks for each item's. One measure of a box then visits a box j levels
below it m^j times. The box at depth d is reached from every layout of every container above it:

    M(d) = c · Σ_{j=0}^{d−1} L(j) · m^(d−1−j)

With m = 1 this is c times the number of layouts above the box. **With m = 2 it is exponential whatever L is**: after
K2-3, L(j) = j + 1 and M(d) = Σ (j + 1) · 2^(d−1−j), which is 2^(d+1) − d − 2 (502 at depth 8). A measure that asked
for an item's content sizes once for the base size and once for the minimum, or once per constraint, would be that.
So invariant Q fixes m = 1 and c ≤ 1 by the cell of §4.1, and a test counts both.

| Nest, d deep | f, c | Layouts of the innermost box at 4, 8, 16 | Measures of it at 4, 8, 16 |
|---|---|---|---|
| rows, main | 2, 1 | 3^d: 81; 6,561; 43,046,721 | (3^d − 1)/2: 40; 3,280; 21,523,360 |
| rows, after PR 5 | 1, 1 | 2^d: 16; 256; 65,536 | 2^d − 1: 15; 255; 65,535 |
| rows, after K2-3 | 1, 1 | d + 1: 5; 9; 17 | d(d+1)/2: 10; 36; 136 |
| columns, stretched (the default), main and after PR 5 | 1, 0 | 2^d: 16; 256; 65,536 | 0 |
| the same after K2-3 | 1, 0 | d + 1: 5; 9; 17 | 0 |
| columns with `align-items: flex-start`, main | 2, 1 | 3^d: 81; 6,561; 43,046,721 | (3^d − 1)/2 |
| the same after PR 5 | 1, 1 | 2^d: 16; 256; 65,536 | 2^d − 1 |
| the same after K2-3 | 1, 1 | d + 1: 5; 9; 17 | d(d+1)/2: 10; 36; 136 |
| columns, `flex: 1 1 0px; min-height: 0`, main and after PR 5 | — | d + 1: 5; 9; 17 | 0 |
| the same after K2-3 | — | 2 | 0 |
| `inline-flex` rows whose writing mode alternates by level, main and after K2-3 | — | at least 2^d: one measure lays the box below out and measures it again (derived, not run) | the same |
| rows with a `visibility: collapse` item at each level, after K2-3 as its plan stands | 2, 1 | 2^(d+1) − 1: 31; 511; 131,071 | 2^(d+1) − d − 2: 26; 502; 131,054 |
| block-main items aligned by baseline at each level, after K2-3 | 2, 1 | 2^(d+1) − 1 | the same |

The last three rows are what the exceptions of §2 and §8 cost. The tests pin them at depth 1 to 4. For the last two: a probe sends two
probes, so p(d) = 2^d, and one definitive layout adds two probes at each level.

The rows of main are derived, and agree with what is measured: rows 3, 9, 27, 81 and columns 2, 4, 8, 16 at depth
1 to 4 (`#11-nested-flex-grid-items-laid-out-twice`, its rows for #1409 and #1416), and 2 to 9 for the columns with `flex: 1 1 0px`
(`nested_columns_are_laid_out_this_often` in crates/layout/elidex-layout-flex/src/tests/auto_main_size.rs). In
those columns only a layout that finds its own height sends F1, and its F4 gives the item a height, so the count adds and
does not multiply.

A stretched column item is not measured: its cross size is known and its main sizes come from F1. A second child at
each level changes none of these numbers for the innermost box.

**The tests.**

| Test (NEW) | Where | Asserts | PR |
|---|---|---|---|
| `nested_rows_are_laid_out_this_often` | elidex-layout, a new file tests/nested_counts.rs (the file K2's plan names) | layouts and content measures of the innermost box of nested rows at depth 4 and 8, one item per level and with a second child: 16 and 15, 256 and 255. Depth 16 (65,536) is in the same test behind `#[ignore]`: it is about 131,000 content layouts of the whole chain, some seconds in a debug build (derived from the 1.1 s for depth 8 on main, handoff/layout/nest-measure-978424cb.md in the PM records). The driver runs it once for the PR's description | 5-A; K2-3 changes the numbers to 5, 9, 17 and 10, 36, 136, and removes the `#[ignore]` |
| `nested_columns_are_laid_out_this_often` (exists, in the flex crate) | its lists | unchanged for the three lists it has | 5-C adds `align-items: flex-start`: 2^d |
| `nested_columns_at_their_fit_content_width` | tests/nested_counts.rs | layouts and measures for `align-items: flex-start` columns at 4 and 8: 16 and 15, 256 and 255; 16 deep behind `#[ignore]` | 5-C; K2-3 as above |
| `the_exceptions_cost_this_much` | tests/nested_counts.rs | the last three rows of the table at depth 1 to 4; the `inline-flex` row also for main's code | 5-C; K2-3 lowers the last two |
| `one_measure_asks_each_item_once` | tests/nested_counts.rs | m = 1: one measure of the outermost of 8 nested `inline-flex` rows measures the innermost box once; the same for columns and for a row whose items have `flex: 1 1 0px` | 5-B for the measure's m, with the counter; 5-A for layout's c |
| `a_definite_basis_asks_no_measure` | tests/nested_counts.rs | c = 0: an item with `flex-basis: 50px; min-width: 0` is not measured, in a row and in a column | 5-A |

Measures are counted in the orchestrator: a `#[cfg(test)]` counter in `content_sizes_by_context` beside
`TRACK_CHILD` (`TRACK_MEASURES` (NEW), crates/layout/elidex-layout/src/layout/tests/mod.rs). Every content measure
of a box that is not replaced passes that function. K2-2 replaces both counters by its ledger.

## §7. Each difference from main's pages

"Worse than main" here means: the page was as the specification has it on main, or nearer to it, and is farther
from it after the PR. A difference that is the specification's value is not worse, also where the page looks less
tidy (row 13 of §4.3).

**Differences that are the specification's.** One line each; the rows are §4.3's and §5.4's.

| Difference | Step | Can a page be worse than main? |
|---|---|---|
| An item with an `auto` or `content` basis starts from its max-content size, not from the container's width (rows 1, 2, 9, 11, 14) | §9.2 step 3 E | no |
| `flex-basis: content` ignores a stated main size (rows 3b, 4a, 23) | §9.2 step 3 E | no |
| `flex: 0 0 content` is no longer 1,000,000px (row 4b) | §9.2 step 3 E | no |
| A vertical item in a column is as high as its content (row 6) | §9.2 step 3 D | no |
| A block-main item is measured at its cross size (rows 7, 21) | §9.2 step 3 E; §9.8 item 3; in an orthogonal flow Writing Modes 4 §7.3.1 | no. Row 7b is not yet the specification's and nearer to it than main |
| A stretched item of a wrapping column has a fit-content hypothetical size (row 22) | §9.4 step 7 | no |
| An item is sized with its children's percentages taken as `auto` (row 13) | CSS Sizing 3 §5.2.1 rule 1 | no: the child's content overflows the child by the specification |
| A stretched image in a row of definite height, or in a column, keeps its ratio (rows 8, 24) | §9.2 step 3 B | no |
| A container is sized by its items' base sizes and factors (M2, M3) | §9.9.1.1 | no. A difference whose only cause is §9.9.1.1 against §9.9.1.2 is not a problem (the intrinsic umbrella §8) |
| A wrapping column is as wide as its lines (M7); collapsed items do not count (M8) | §9.9.2; §9.9.1.1 | no |

**Where the measure was short of layout.** PR 5-A makes every inline-main item as wide as the measure says. Where the
measure returns less than the content needs, the item would be too narrow; on main it is a share of the container,
wrong and usually wide enough. The measure is put right before PR 5-A, so none of these pages gets worse (PM 4029,
PM 4034); that is why PR 5-D and PR 5-B come before it. "Measured by" is an `inline-block` around the content on main, "needs" is what the content takes up; both
measured, the item on main is 300 wide in each.

| Shape | Needs | Measured by | Put right by |
|---|---|---|---|
| W1. A table, two 40px cells, `border-spacing: 2px` (the user-agent value) | 86 | 82 | **5-0a**: CSS Tables 3 §3.8.2 |
| W2. A table with a `rowspan` cell; a `col` of 100px; a caption of 100px | 80; 100; 100 | 50; 40; 40 | **5-0a**: §3.8.3, §3.9.1 |
| W3. Floats of 40 and 60 side by side; a float of 40 beside an `inline-block` of 60 | 100; 100 | 60; 60 | **5-0b**: derived from CSS Sizing 3 §2.1 with CSS 2 §9.5, §9.5.1, §9.5.2 |
| W4. `column-count: 2; column-gap: 0` with two 50px blocks | 100 | 50 | **5-0c**: derived from CSS Sizing 3 §2.1 with CSS Multicol 1 §3.4 |
| W6. A row item `display: flex` > an item `flex: 0 0 200px` holding `ib(40)` (derived) | 200 | 40 | **5-B**: §9.9.1.1 |
| W7. In a row `height: 100px`, a stretched item > `<img style="height:100%">` of natural size 60×30 (derived) | 200 | 60 | **5-D**: Flexbox §9.8 item 3 |
| W8. A row item `<button style="display:inline-flex">` holding 200px (derived; `display` is blockified to `flex`) | 200 | 54, the constant natural width | **5-B**: HTML §15.5.3, a button whose computed `display` is flex or grid behaves as that |
| W5. A 30px box in an orthogonal block in an `inline-block` | 30 | 0 | **5-0a** for cells, **5-A** (§4.5) for flex items; other boxes keep 0 until the intrinsic umbrella's PR 4 |

- **W8 is a part of `#11-button-layout`**: `content_sizes_for` (elidex-layout-block, intrinsic/mod.rs) answers with the natural size before it looks at the
  formatter; its comment says that for a `<button>` with flex or grid the measure is the wrong side. PR 5-B asks the formatter for those two, and "replaced" in this
  plan leaves such a button out: it is sized as any flex or grid container, and keeps its probe. A button with another `display` keeps its natural size on both sides, until that slot.
- **Two table shapes stay short of the specification**. The first: in a vertical table layout and the measure read different values of `border-spacing`
  (`#11-vertical-table-physical-axes`). A table with two unequal values can be placed wider than its measure. PR 5-0a makes both read one function for the spacing, so that the difference
  is gone before PR 5-A (the test is a row item with such a table); the wrong axis stays with the slot.
  The second: an orthogonal cell that is a multi-column container keeps its stated size as its minimum, because multi-column layout does not report the size of its contents
  (`#11-orthogonal-multicol-cell-minimum-is-its-width`); layout and the measure agree there.
- A grid whose tracks are named only by `grid-template-areas` was on this list. It is not short: 100 needed, 100
  measured.
- **One shape keeps a number too small by definition**: a container with `column-width` and no `column-count` whose content is
  about twice that width or more. More width gives more columns and never wider ones, so the definition decides no
  size, and it stays what it is for a block.
- **5-0b errs to the wide side.** Heights are not known in a measure, so a float counts until the next `clear` of its
  side. And layout does not yet shorten lines beside a float (`#11-line-box-float-narrowing`) or place a
  formatting-context box beside one (`#11-bfc-root-beside-float-overlaps`): until it does, such an item has free
  space of the float's width. Nothing is cut off.
- A float's own `auto` width does not read this measure but `max_content_width`; it does not change here (the
  intrinsic umbrella's PR 3).

PR 5-D and 5-C make no page worse (derived): the differences of 5-D are in the first table; 5-C
replaces a fit the entry already makes from the same measure, so it brings no new shortfall to a column.

**One kind of page is worse between 5-B and 5-A**: a container fitted to its content that holds an `auto` item beside one with a definite basis that can
shrink. Page: `inline-flex` > an `auto` item holding `ib(40)`, an item `flex: 0 1 200px` holding `ib(60)`. Main: container 100, items 40 and 60. After 5-B: the container is
240 as §9.9.1.1 says, but the `auto` item still starts from 240, and they are 131 and 109. After 5-A: 40 and 200, the specification's (all derived). 5-A
cannot come first (W6), so 5-A's branch is made on 5-B's and they land one after the other (PM 4053): 5-B lands when the review of 5-A's diff has no
finding left, 5-A is then put on main at once with no other layout pull request between, and if it stops for more than a day after its CI,
the revert of 5-B goes to the PM. No test pins the numbers in between; the driver runs this page once at 5-B's head, with those of §5.4, and 5-A brings the
test with 40 and 200.

## §8. The acceptance condition for K2-3

**In one layout of a flex container, an item is sent at most one measuring layout. F1 and F3 do not both remain for
any item.** By the item's axis, after PR 5-A and 5-C:

| The item | F1 (for its main sizes) | F3 (for its cross size) |
|---|---|---|
| inline-main, not replaced | never | one, if its cross size is not stated; if it is, none, or one baseline request where the container aligns it by its baseline |
| block-main, not replaced | one, at its cross size, if its base size, its automatic minimum or its contribution needs its block extent; none if the basis is definite and the minimum is stated | never |
| replaced, on either axis | never: the solver | never: the solver; one baseline request where the container aligns it by its baseline (a `<button>` has text, whose baseline only a layout gives) |

It holds by construction (invariant X × P): F1 is sent only where the main axis is the item's block axis, F3 only
where it is the item's inline axis, and both sites assert it in debug builds.

**Named exceptions.** Each is more than one probe of an item in one layout of its container, and none is F1 with F3.

| | Exception | Probes | Kind in K2's plan |
|---|---|---|---|
| X-a | A container with a `visibility: collapse` item runs its lines twice (§9.4 step 10). F3 is sent again in the second round for every item with an `auto` cross size, as on main; the baseline request only at another main size | 2 | a request of the second round; K2-2 names it. To send it only at another main size is K2's to decide: `asked_main` cannot record it, since it means "this request is the placing one" |
| X-b | A block-main item that the container aligns by its baseline on a horizontal main axis: F1, and the baseline request at its used sizes | 2; with X-a 3 | `Ordinary` and `Baseline` |
| X-d | A container fitted to its content (`inline-flex`) with an item whose block extent its measure asks for: a block-main item of a row (then the layout sends F1), an inline-main item of a column (then F3) | 2, one of them by the measure | the measure's probe; receiver as for the exception of §2. With X-b 3, with X-a and X-b 4 |

The entry's two layouts of a scroll container are not requests of the flex container (the layout umbrella's E7).

**The test**, `an_item_gets_at_most_one_measuring_probe` (NEW, elidex-layout, tests/nested_counts.rs): for each cell
of X1 × X5 × X2 (definite, `auto`, `content`) × the minimum (`auto`, 0) × X6, one layout of a container with one
tracked item; the probes of the item are its dispatches less the definitive one, and the test asserts 1 or 0 as the
table above says. It asserts the numbers of the table for X-a, X-b, X-d and their pairs, by name, so that a new second probe fails. PR 5-C lands it. K2-2
moves it onto the ledger.

**What K2's plan assumed, checked against this plan** (K2's draft 5, §4):

- "F1 goes for a horizontal main axis and F2 goes": by the item's axis, not the physical one. F2's last layout
  goes in PR 5-C.
- "For a vertical main axis F1 stays, at the item's cross size, at most once per layout": for a block-main item on
  either physical axis.
- "a column whose items are in a vertical writing mode: E1, two probes" (K2 §6): by the item's axis it is inline-main, with F3 only: one probe.
- "F3 goes there, except where the item's inline size depends on its block size (E1)": after PR 5-C there is no
  such item. In this engine the only box whose inline size follows its block size in a layout is a replaced box
  with a ratio, and the solver answers for it. A wrapped column container or a multicol as an item is given its
  inline size by the measure on main already (§4.2 (a)). So K2's `CrossAtMainSize` has no sender.
- c is 1 in a row; in a column 0 for a stretched item of a single line and 1 for a fit-content width: as §6.
- A `flex: 1` column item with a zero minimum needs no F1 where the container's height is assigned: unchanged
  (`needs_content_height`).

## §9. Pull requests, files and size

Each pull request answers one question. Lines are estimates of ADDED lines.

| PR | The one question | Files | Production | Tests |
|---|---|---|---|---|
| **5-0a** | What are the content sizes of a table, and its column widths? | elidex-layout-table: a new intrinsic.rs, helpers.rs, algo.rs (layout gives its columns out from the same column measure); elidex-layout-block: intrinsic/table.rs goes, lib.rs (the mark of §4.5), intrinsic/mod.rs (`participating_children` becomes public) | 250 | 550 |
| **5-0b** | What are the content sizes of a block with floats? | elidex-layout-block: intrinsic/block.rs | 110 | 220 |
| **5-0c** | What are the content sizes of a multi-column container? | elidex-layout-multicol: a new intrinsic.rs; elidex-layout: intrinsic/mod.rs | 80 | 150 |
| **5-A** | What is the flex base size of an inline-main item? | elidex-layout-flex: helpers.rs, main_size.rs, flexible_lengths.rs, lib.rs, algo.rs (`build_line_ranges`); tests of both crates | 80 | 380 |
| **5-B** | What are the min-content and max-content sizes of a flex container? | elidex-layout-flex: a new intrinsic.rs, helpers.rs, main_size.rs, lib.rs; elidex-layout-block: intrinsic/block.rs (the flex half goes), intrinsic/mod.rs (`item_children`, `ContentQuestion`), lib.rs (`may_probe`); elidex-layout: intrinsic/mod.rs (with the test counter), tests/nested_counts.rs | 240 | 500 |
| **5-C** | What are the main sizes and the cross size of a block-main item, and of a replaced item on either axis? | elidex-layout-flex: helpers.rs, main_size.rs, algo.rs; elidex-layout-block: block/sizing.rs (`fit_inline_content` takes the basis and the assignment in place of a whole input), block/children/helpers.rs; `FitTarget::FitContent` goes from lib.rs and the entry; tests of both crates | 150 | 380 |
| **5-D** | What does a definite cross size change in an item's main sizes? | elidex-layout-block: intrinsic/mod.rs, intrinsic/block.rs; elidex-layout-flex: helpers.rs; the three other callers of `content_sizes` (the entry, the grid crate's position.rs); block/replaced.rs (`replaced_content_size`) | 110 | 280 |

**PR 5-D in one paragraph.** `content_sizes` gains one parameter: the content-box size the box's container has set
on the axis that is not asked, where that size is definite. Only flex passes one, for a stated cross size and for
§9.8 item 3. It reaches two places. The replaced branch hands it to the solver as an assigned size, so the asked axis
follows through the ratio: that is case B, and the transferred size suggestion of §4.5. The block measure uses it
as the reference it gives the box's children, in place of what the box's own style states (`child_reference`): that
is the percentage reference the intrinsic umbrella's §7.1 leaves to PR 5. On main one question of flex reads it, the automatic minimum; PR 5-A adds the base size. A replaced item then needs no F1 in a
row (5-A), and no F1 or F3 on either axis after 5-C. The PR's description names `#11-button-layout`: its trigger is not fired, since no rule of
replaced sizing changes; a `<button>` keeps its natural size.

**Order.** 5-0c → 5-0b → 5-0a → 5-D → 5-B → 5-A → 5-C, then K2-1. 5-A needs all before it (§7): it makes an item as wide as the
measure says, and 5-0a to 5-0c, 5-D and 5-B are what the measure lacks. 5-0a comes last of the first three: after it a table column is as
wide as the measure of its cells says. 5-D comes before 5-B, whose measure takes its parameter and `replaced_content_size`, so
that nothing lands between 5-B and 5-A (§7). 5-C needs 5-A and
5-B: it changes `measured` for both askers at once. K2-3 needs 5-A and 5-C. K2-1 and K2-2 change no result, so they can be written while
5-A and 5-C are in review.

**Why this cut.** 5-B holds the asker axis and no change of layout's own numbers. 5-D holds the ratio and the reference. 5-A is the page-visible change
and holds one axis, the basis case, for inline-main items. 5-C holds the cross-size axis for block-main items.
5-0a to 5-0c are prerequisites with a value of their own.

**Files over 1000 lines.** None of the production files is (verified 2026-12-27 with `wc -l`: the largest touched is lib.rs of
elidex-layout-block with 958 lines). The tests go into new files. The type of `no_probe` changes one word in each test that builds a
`LayoutEnv` by hand; one of them, tests/block_level_inline.rs in elidex-layout, has 1075 lines. PR 5-0a gives `LayoutEnv` no new
field and that file no test, so it is not split for this word.

**Existing tests that change value.** Any test with a row item of `auto` width and an `auto` or `content` basis
changes in 5-A. Their number is not known without a run: most fixtures of the flex crate build items with stated
sizes (`flex_item(width, height)` in its tests/mod.rs). The driver runs both suites on the branch of each PR before review
and lists every changed expectation with its row of §4.3 or §5.4, or its count of §6, in the PR's description. A changed value that no row
explains stops the PR.

These tests hold counts that this unit lowers (new numbers are derived; the driver takes them from the run and explains each by §6):

| Test | Now | Changes in |
|---|---|---|
| `number_of_layouts_in_nested_baseline_containers` (elidex-layout, tests/flex_baseline.rs) | `[[1,32,243],[7,33,244]]` | 5-A: 243 and 244 fall |
| `nested_column_layout_counts` (elidex-layout, tests/column_flex_cross.rs) | 3, 9, 27, 81 for `flex-start` and `wrap` | 5-C: 2, 4, 8, 16 |
| `only_the_fit_content_item_needs_a_cross_size_probe` (the same file) | `[3,2]` | 5-C: `[2,2]` |
| `case30_floats_count_as_blocks` (elidex-layout-block, intrinsic_pr1/values_b.rs) | 60 / 60 | 5-0b: a value, by its rule |

## §10. Tests

Beside the count tests of §6 and the probe test of §8. All are NEW. Layout tests are in elidex-layout, which has the
real dispatch; the measure's values are asserted through an `inline-flex` container laid out in a wide and in a 1px
block, as the driver's file does.

| Test | Shows | PR |
|---|---|---|
| `a_row_item_starts_from_its_max_content_size` | rows 1, 2, 4a, 4b, 14 of §4.3, and the umbrella's page: two links with `gap: 20px` in a 1024px viewport, each as wide as its content | 5-A |
| `every_kind_of_item_has_its_base_size` | rows 3a, 3b, 9 to 12 and 17: one fixture per `FormattingContext`, by a `match` without a wildcard arm, and the replaced kinds. Each also compares the item's width with the width of the same content laid out alone in a wide block, and expects them equal | 5-A; 5-C adds the column of each |
| `the_measure_covers_what_layout_places` | W7 in 5-D, by the automatic minimum of a `flex: 1` item. W6 and W8 in 5-B, as an `inline-flex` whose width is the measure. Then W1 to W8 as a row item, and the area-only grid: the item is as wide as its content needs; the `column-width` shape of §7 pinned at its value | 5-B, 5-D, 5-A |
| `an_orthogonal_box_in_an_atomic_is_counted` | §4.5: the item is 30 wide; an `auto` column > a vertical item `flex: 1 1 0px` with a horizontal block in an atomic is as high as on main; the next one starts at 30, also with `overflow: hidden`; boxes, fragments, paint and hit test after the probe | 5-A |
| `orthogonal_boxes_are_laid_out_this_often` | §4.5: the three nests at depth 1 to 4 against main's numbers | 5-A |
| `a_percentage_child_is_measured_as_auto` | row 13 | 5-A |
| `items_of_a_fitted_container_keep_their_sizes` | §4.4 | 5-A |
| `the_item_axis_decides_in_every_writing_mode` | X6 × X1: the four containers, each with a horizontal and a vertical item; row 6; and row 7 of the intrinsic umbrella, the two gaps in a vertical container | 5-A; 5-C adds the block-main halves |
| `the_two_cases_of_the_ideal_algorithm` | M2, M3, M4; M8b in layout | 5-B; M8b 5-A |
| `a_block_main_item_has_three_numbers_in_the_measure` | §5.1: the example; `flex-basis: content; width: 100px` with 20px of content; a stated minimum | 5-C |
| `an_orthogonal_item_fits_the_stand_in_space` | §4.2: rows 7a, 7b; a hundred 20×40 boxes are 300 high in a 300px row; F1 and F4 see one height | 5-C |
| `three_numbers_three_rules` | M9: the contribution 100, and a second page whose container size shows the base size 60 and the minimum 20; 5-A adds row 4a, the same three in layout | 5-B, 5-A |
| `a_wrapped_container_has_these_sizes` | M5, M7, M7a to M7d; the single-line fallback of §5.3 with its slot named | 5-B |
| `the_measure_counts_the_items_layout_places` | L: for each fixture of the flex suites, the entities the measure sizes are those layout places, and text runs besides; M8, M10 | 5-B |
| `a_column_item_is_measured_at_its_cross_size` | rows 7a to 7c, 21, 23; the pages of `#11-column-flex-base-size-at-fit-content-width` and of `#11-flex-automatic-minimum-measured-at-1px` | 5-C |
| `the_cross_size_of_a_column_item` | X5: the four values of §4.2 (a); row 22; a vertical item in a row that is not stretched (`#11-orthogonal-flex-item-fit-content-cross-size`, written first and seen to fail on main) | 5-C |
| `the_probe_and_the_placing_see_one_width` | S: an item that is not stretched, with a child whose `padding-top` is 10%: the item's height is the padding F4 places | 5-C |
| `a_stretched_image_keeps_its_ratio` | row 8; the same with `max-width`; with `align-self: center` (no definite cross size: 60 wide) | 5-D |
| `a_replaced_item_is_never_probed` | an image, an `<iframe>` and a text `<input>` as items of a row and of a column: no probe, by the counter of §8; the column image with `flex: 1` of §4.2 is 400×200, and row 24; with `align-items: baseline` one, and a `<button>` keeps the baseline of its text | 5-C |
| `a_stretched_item_gives_its_children_a_reference` | an item stretched in a row of height 100 that holds an image with `height: 50%`: the item is 100 wide in the measure and in layout | 5-D |

**Supported surface.** These tests are the engine's own. The flex plugin's WPT subset is not widened by this plan;
the driver records the subset's result before 5-B and after 5-C in the PR descriptions, and a new failure in it
blocks.

## §11. Slots

Texts cite a file and a symbol. The driver hands them to the PM; this plan edits no ledger.

**Closes.**

| Slot | By | Why |
|---|---|---|
| `#11-column-flex-wrap-stretched-item-hypothetical-size` | 5-C | The hypothetical cross size of a stretched item is fit-content (§4.2 (a)); row 22 |
| `#11-column-flex-base-size-at-fit-content-width` | 5-C | F1 is made at the item's cross size (§4.2 (b)); row 21 |
| `#11-orthogonal-flex-item-fit-content-cross-size` | 5-C | The cross size of every block-main item comes from `hypothetical_cross`, in every writing mode |
| `#11-flex-automatic-minimum-measured-at-1px` | 5-C | `block_axis_minimum` is deleted; the minimum is read from F1 at the item's cross size. Its second facet, `flex-basis: content` with a stated size, is closed by 5-A in a row (row 4a) and by 5-C in a column (row 23); a grid or a table in a column goes to `#11-layout-outcome-without-content-size` |

**Moves** (stays open; PR 5 is no longer its trigger).

| Slot | Why PR 5 does not take it | New trigger |
|---|---|---|
| `#11-flex-auto-margin-overflow-rtl` | The defect is in the arithmetic of `item_placements` (algo.rs): where an `auto` cross margin puts an item that overflows. PR 5 changes how sizes are found and no placement | the next PR that changes `item_placements`; K2-3 does not |

**Narrows.** The text to append:

- `#11-flex-item-percentage-after-cross-size` (PR 5-C writes its page first and sees it fail on main): "PR 5-C (docs/plans/2026-12-flex-items-measured.md §4.2) closed what this row describes, the
  inline axis: `placing_input` (elidex-layout-flex algo.rs) hands the cross size down as definite where the
  cross axis is the item's inline axis. What is left: an item that is not stretched in a row. Its height is still
  `SizeOrigin::Content` in `placing_input`, so a child's percentage height does not resolve against it (CSS Flexbox 1
  §9.8 item 4). Trigger: a PR of its own after K2-3, since it changes what F4 answers, which K2's T-equal compares."
- `#11-layout-outcome-without-content-size`: "Since PR 5-C the same gap is met by a vertical item in a row:
  `measured` (elidex-layout-flex main_size.rs) serves both physical axes. And `flex-basis: content` of a grid or a table with a stated height in a column returns that height as the base size."
- `#11-flex-basis-sizing-keywords`, its facet of PM 3684: "Closed by PR 5-A for an inline-main item and by PR 5-C
  for a block-main item whose formatter reports its content extent: `flex-basis: content` no longer returns a stated
  size. A grid, a table or a replaced box in a column still does (`#11-layout-outcome-without-content-size`)."
- `#11-vertical-flex-auto-block-size`: "PR 5 does not close it. What it needed of PR 5 is there after PR 5-C: the
  layout that measures a block-main item serves a horizontal main axis. What is left is the container's own size:
  `main_sizing` and `content_width` in `layout_flex` (elidex-layout-flex lib.rs) take the available width for an
  `auto` block size on a horizontal axis. Trigger: a PR of its own after PR 5-C."
- `#11-orthogonal-flow-indefinite-available-space`: "Since PR 5-C one more place takes the containing block's width where §7.3.1 has its
  constraint: `hypothetical_cross` (elidex-layout-flex, helpers.rs), for a vertical item in a row with no known cross space. It reads the space with
  `used_inline_size`, as lines and floats do. `shrink_to_fit_input` (elidex-layout) has a stand-in of its own, the percentage reference or 0. Page: a 300px row with an
  item `writing-mode: vertical-rl` that holds ten 20×40 inline-blocks: 40 wide and 300 high, by the specification 20 and 400 (derived)."
- `#11-intrinsic-contribution-producer`: "PR 5 is docs/plans/2026-12-flex-items-measured.md §9. Row F is closed by 5-B,
  5-A and 5-C. Row 7 was right on main when PR 5 was planned and is pinned by 5-A. Rows 11 and T2 are closed by 5-0a,
  floats side by side by 5-0b, ahead of PR 2 and PR 3. Left for PR 4: an orthogonal box in an atomic counts 0
  wherever the asker is not a flex container, and in the automatic minimum of a flex item with a definite basis. An `inline-block` around an `inline-block` around a `vertical-rl`
  block with a 30px box is 0 wide and the next box lies on its content (measured at 5fb8f3bbd)."
- `#11-nested-flex-grid-items-laid-out-twice`: the measured counts of §6 after 5-A and after 5-C, from
  `nested_rows_are_laid_out_this_often`.
- `#11-aspect-ratio-automatic-minimum`: "When `aspect-ratio` is supported, case B of CSS Flexbox 1 §9.2 step 3 and
  the transferred size suggestion of §4.5 read the same ratio: `collect_flex_items` (elidex-layout-flex helpers.rs)
  takes it from the natural size only (PR 5-D)."
- `#11-kept-layout-result-shapes-above-constant`, item (2)(g): "Closed by PR 5-C: no column flex item is sent a second measuring layout because its inline size depends on its block
  size; the solver gives a replaced item's."
- `#11-auto-width-table-fills-container` and `#11-nested-table-cells-laid-out-twice`: 5-0a's landing has the texts (the part of row T it takes; the new count of cell layouts).
- `#11-button-layout`: "Since PR 5-B the measure asks the flex or grid formatter for a `<button>` with that `display`; layout did so before. What is left is a button with any other `display`." No trigger of the row is fired: no rule of replaced sizing changes.

`#11-grid-track-ignores-minimum-contribution` is not changed. A flex container that is a grid item has other
min-content and max-content sizes after 5-B (M2, M3, M7, M8), and a track reads them; no rule of the grid changes.

**New.**

**`#11-column-wrap-flex-cross-size-needs-block-extent`** — Owner Layout, **Re-eval-date**: 2027-02-28.

> **Defect** (CSS Flexbox 1 §9.9.2). The max-content cross size of a multi-line column flex container is "the sum of
> the flex line cross sizes resulting from sizing the flex container under a cross-axis max-content constraint". The
> lines depend on each item's main size. Where the main size of an item that is not replaced is a block extent that only a layout gives (an `auto` or `content` basis,
> or an automatic minimum above a definite basis), `compute_flex_intrinsic` (elidex-layout-flex, intrinsic.rs) takes the container for
> single-line and returns the largest contribution. Page: `display: inline-flex; flex-direction: column; flex-wrap:
> wrap; height: 20px` with two items that each hold a 20×20 box: 20 wide, and 40 by the specification (derived). With
> `height: 20px` on the items it is 40 after PR 5-B. Why later: it takes a second layout of the item in one measure; the block-extent question of PR 4
> of docs/plans/2026-12-intrinsic-contribution-producer.md gives the number. Trigger: that PR.

**`#11-flex-item-cross-size-ignores-used-main-size`** — Owner Layout, **Re-eval-date**: 2027-02-28.

> **Defect** (CSS Flexbox 1 §9.4 step 7: the hypothetical cross size comes from "performing layout as if it were an
> in-flow block-level box with the used main size and the given available space, treating auto as fit-content"). The cross size of a block-main item is found
> before its main size (`shrink_to_fit_input` in elidex-layout on main; `hypothetical_cross` in elidex-layout-flex after PR
> 5-C), so a percentage of the used main size inside it counts as `auto`. Page: `display: flex; flex-direction:
> column; height: 200px; align-items: flex-start` > an item `flex: 1` > `<img style="height:100%">` of natural size 60×30: the item
> is 60 wide and the image overflows it; 400 by the specification (derived, not run). Why later: the used main size is found after the cross size, so the
> cross size must be asked for a second time where the item has such a child. Trigger: a PR of its own after PR 5-C; the parameter of
> `content_sizes` that PR 5-D adds carries the size.

## §12. Open questions

1. Decided (PM 4029, 4034): the measure is put right before PR 5-A, by 5-0a to 5-0c and §4.5.
2. Decided (PM 4029, 4033, 4039, 4040): the rows 5-0a and 5-0b take from the intrinsic umbrella's PR 2 and PR 3. Of row T, 5-0a takes "columns share space
   without regard to content" (§3.9.3), and with it the 1px and infinite layouts of a cell. Left for PR 2: the used width of an `auto` table, centring, percentage
   columns, collapsed borders in the measure, and the minimum of a cell with a stated width, which stays main's. 5-0a goes before BF-3, which PR 2 waits for
   (§10.1 D10 there): it calls `collect_col_info` and does not change it.
3. Decided: 5-D is before 5-A, so before K2.
4. Decided: 5-D and 5-B before 5-A, 5-C last (§9 Order; reported to the PM).
   The page of §7 that is worse between 5-B and 5-A: decided (PM 4053), 5-A stacked on 5-B.
5. **The inline-axis half of `#11-flex-item-percentage-after-cross-size` in 5-C.** It changes what F4 hands down,
   which is more than a size. Without it F1 and F4 see different widths (invariant S), so this plan takes it.
   Recommendation: keep it in 5-C, with its own commit and test.
6. **For K2's plan**: `CrossAtMainSize` has no sender after 5-C (§8). X-b is a second probe at default alignment
   only for a vertical item in a baseline row.

## §13. What was checked, and what was not

**Read at 5fb8f3bbd**: the flex crate's helpers.rs, main_size.rs, algo.rs, rounds.rs, lib.rs, flexible_lengths.rs
and baseline.rs; of elidex-layout-block intrinsic/mod.rs, own.rs, block.rs, table.rs, dispatch.rs, block/replaced.rs,
block/sizing.rs, block/inline_geometry.rs, the first half of `layout_block_inner`, and the input and assignment
types of lib.rs; of elidex-layout the entry (`dispatch_layout_child`, `shrink_to_fit_input`, `dispatch_inner`) and
`content_sizes_by_context`; the test harness `Page`. Not read: fragment.rs and align.rs of the flex crate, the grid
and table crates, the inline measure, `stack_block_children`, the multicol crate.

**Specifications**, by `webref body`: css-flexbox-1 `line-sizing`, `min-size-auto`, `flex-basis-property`,
`cross-sizing`, `definite-sizes`, `intrinsic-main-sizes`, `intrinsic-main-sizes-ideal`,
`intrinsic-main-sizes-multiline`, `intrinsic-cross-sizes`, `intrinsic-item-contributions`; css-sizing-3
`auto-box-sizes`, `cyclic-percentage-contribution`; css-writing-modes-4 `orthogonal-layout`; css-tables-3
`computing-cell-measures`. The `auto` keyword of `flex-basis` is in §7.1: it "retrieves the value of the main
size property as the used flex-basis. If that value is itself auto, then the used value is content"; `resolve_flex_basis` does that.

**Each engine value.**

| Value | Kind |
|---|---|
| Layout counts of main: rows 3^d, columns 2^d and d + 1 at depth 1 to 4 or 8 | measured (the slot `#11-nested-flex-grid-items-laid-out-twice`; the flex crate's test) |
| "Main" in §4.3 and §5.4, and the numbers of §7 | measured by the driver at 5fb8f3bbd, but for rows 3a, 3b, 8, 17, 23 and 24, M7a to M7d, M8a, M8b and M10, which are derived |
| Every "After" value | derived |
| The counts of §6 after PR 5 and after K2-3; all measure counts | derived |
| "F1 returns the container's width less the item's edges for a block with `width: auto`" | read (`inline_geometry`, the F1 input in `collect_flex_items`) |
| "A flex item's `display` is block-level" | read (`blockify_display` in elidex-style) |
| "F3's fit is the measure's value for an item that is not replaced" (§4.2 (a)) | derived from `shrink_to_fit_input`; not run. If `layout_table` returns a width other than the one assigned, a table item differs |
| "The solver gives F1 and the measure the same size for a replaced item with an `auto` basis" (row 3a) | read (`used_replaced_size`) |
| §4.5: the count where rows nest | derived |
| §4.5: the count where rows and orthogonal boxes alternate | not derived; the test runs it |
| §4.4: rounding can leave the sum above the container's size | derived from `resolve_flexible_lengths`; whether inline layout breaks a line at a difference of that size is not read. R1 of the driver's file shows the page |
| The line estimates of §9 | estimates |

**Run by the driver** at main 5fb8f3bbd with rustc 1.99.1: the pages of §4.3, §5.4 and §7, the pages of the slots of
§11, row 7 of the intrinsic umbrella, and the counts of §6 at depth 1 to 4 and 8 (rows and columns at `flex-start`
6,561, stretched columns 256). Log: handoff/layout/pr5-main-values-run.log and pr5-w5-result.md in the PM records.

**Not done.** No code. The claims this plan is least sure of: that W1 to W5 are all the shapes where the measure is
short of layout (they are those the intrinsic umbrella names, plus W1's reading; the comparison in
`every_kind_of_item_has_its_base_size` is what finds others); that removing F3 for a block-main item changes no value
but the stretched one (the table case above); that the tolerance of §4.4 is needed and is enough (the seven items
of 33px keep their size on main); and the count of §4.5 where rows and orthogonal boxes alternate.
