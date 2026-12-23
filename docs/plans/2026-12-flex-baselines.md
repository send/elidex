# The flex baseline fix: which item's baseline a flex container uses, and where it reads it

Layout · per-PR plan, draft 1, 2026-12-24 · PM 3007 · the flex half of
`#11-flex-grid-baseline-fallback-reads-stored-box`

**Base.** Main 121ac325d. The flex crate there is the one of #1210 (39f971d25; no difference in
crates/layout/elidex-layout-flex). **Above it**: the umbrella, docs/plans/2026-12-layout-reuse-within-pass.md at
9bc8d2f0a on branch `layout-k2-flex-plan` (§5.2 "The fix", the row of this unit in §6, the widened slot text in §9.2);
main has an older copy. **After it**: K2 (flex), docs/plans/2026-12-k2-flex-plan.md at 8cbc053ef on the same branch,
which takes three functions from this unit (§4.3).

**Words.** "Read" is a fact taken from the source at the base. "Derived" is worked out and not run. No cargo command
was run for this plan. `(NEW)` marks a name that does not exist yet.

## §1. What changes

A flex container reads its items' baselines from their stored `LayoutBox`. Two of those boxes are not this call's:
an item with a stated cross size is not laid out before the read, and the container's own baseline is the first
item's stored position minus the container's origin. And the questions "whose baseline sizes the line", "does the
first line have a shared baseline" and "which item gives the container's baseline" are answered in four places by four
conditions, one of them the sign of a number.

After this unit:

- every baseline comes from the `LayoutOutcome` of a request this call sent, or is synthesized from sizes;
- `position_items` is a step that computes every item's position and size, and the placing calls;
- three functions answer the three questions, from Flexbox §8.3, §8.5 and §9.4, and nothing else in the crate does.

Results change on the pages of §5, rows 3 to 10. Rows 1 and 2 are right on main and stay so, each with a test.

**ECS check.** A stored `LayoutBox` is a component that the definitive layout writes for the systems after layout. A
layout call that reads it back takes a fact of an earlier call for a fact of its own; this unit removes those reads and
adds no component, no table and no field of an entity.

## §2. Coupled invariants

- **R — Returned, not stored.** A baseline the container uses is in the outcome of a request this call sent, or is
  synthesized from sizes this call computed.
- **P — Positions are arithmetic.** The position and size of every item are computed without a request. The container's
  baseline is an item's baseline plus that item's computed offset.
- **A — One axis.** A baseline answer is the offset of a horizontal baseline from the top of the content box (read).
  It is used only where the baseline needed is horizontal. Where a vertical one is needed, the item is treated as
  having none; a number is never taken for the other axis.
- **F — One function per question.** Line sizes, alignment and the container's baseline ask the same three functions
  (§4.3). No call site has a condition of its own.
- **V — Items, not signs.** Whether a line has a shared baseline is a fact about its items. The value may be zero or
  negative.

| Pair | Required intersection |
|---|---|
| R × P | The container's baseline needs the item's offset before or without a placing call. P gives it, so no stored position is read. |
| R × A | An item that this call asked and that has no horizontal baseline answers `None`, and is synthesized; a stored number cannot fill in. |
| R × F | The functions take the baselines read so far as an argument. None reads a component or sends a request. |
| P × F | `sources` returns a synthesized value, which is an edge of an item at its computed position. |
| A × F | Each function is given the two facts that decide the axis: whether the main axis is horizontal, and the container's writing mode. |
| A × V | With the axis missing there is no shared baseline at all, which differs from a shared baseline of 0. |
| F × V | `shared_baseline` returns an `Option`; its callers never compare the number with 0. |
| R × V, P × A, P × V | None. |

## §3. Spec coverage map

Section numbers and titles from `.claude/tools/webref coverage-map`, prose from `.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS FLEXBOX 1 §8.3 Cross-axis Alignment: the align-items and align-self properties | `baseline`: "The flex item participates in baseline alignment: all participating flex items on the line are aligned such that their baselines align, and the item with the largest distance between its baseline and its cross-start margin edge is placed flush against the cross-start edge of the line. If the item does not have a baseline in the necessary axis, then one is synthesized from the flex item’s border box" | horizontal main axis: built. Vertical main axis: no answer has that axis (A) | `read_at_measuring` (NEW), `cross_align_offset` | ✗ (vertical main axis: the axis slot, §8; `wrap-reverse`: `#11-row-flex-wrap-reverse-cross-start-alignment`) | yes |
| CSS FLEXBOX 1 §9.6 Cross-Axis Alignment | step 2: "Align all flex items along the cross-axis per align-self, if neither of the item’s cross-axis margins are auto" | an item with an auto cross margin does not participate | `read_at_measuring` | ✓ | yes |
| CSS FLEXBOX 1 §9.4 Cross Size Determination | step 2.1: "Collect all the flex items whose inline-axis is parallel to the main-axis, whose align-self is baseline, and whose cross-axis margins are both non-auto"; step 2.3: "the largest of the numbers found in the previous two steps and zero" | collected: a participating item in a horizontal writing mode, on a horizontal main axis | `collected` (NEW), `line_cross_sizes` | ✗ (vertical main axis: the axis slot; collapsed items, step 4: `#11-flex-collapsed-item-strut-second-round`) | yes |
| CSS FLEXBOX 1 §8.5 Flex Container Baselines | main-axis set, steps 1, 3, 4 and 5; cross-axis set, steps 1 and 2 | a container in a horizontal writing mode: a row has the main-axis set, a column the cross-axis set. A container in a vertical writing mode: its set is vertical (A) | `shared_baseline` (NEW), `sources` (NEW) | ✗ (main-axis step 2, last baselines: `AlignItems` has no such value, read; a vertical container: the axis slot) | yes |
| CSS ALIGN 3 §9.1 Determining the Baselines of a Box | "Each box, for a given axis, has potentially a first baseline set"; "If a box that participates in baseline alignment has no baseline set, then its alignment baseline is synthesized"; "synthesize the alphabetic baseline from the line-under line" | an item's answer is its formatter's; synthesis here is the bottom border edge, the line-under edge on a horizontal axis | `FlexItem::baseline_or_synthesized` | ✓ for the horizontal axis | yes |

**Breadth**: K=2 specs, M=5 entries (verified 2026-12-24 by `.claude/tools/webref coverage-map`). **Split decision**:
the breadth asks for no split; §7 splits the move of code from the change of results.

### §3.1 User-input touch audit

Page CSS reaches every branch: `align-items`, `align-self`, margins, `order`, `flex-wrap`, `writing-mode`. No new input
reaches the engine. One request is added for a baseline-aligned item with a stated cross size, a layout that an item
with an auto cross size has today; nesting such items costs what nesting auto items costs. `MAX_LAYOUT_DEPTH` is
unchanged.

## §4. Design

### §4.1 The specification: two axes, three sets of items

Baseline **alignment** runs along the main axis (Box Alignment 3 §9.2: flex items share an alignment context "along the
flex container’s main axis"), so the baselines it compares are parallel to the main axis. The container's **own**
baseline set is parallel to its inline axis: Flexbox §8.5 gives the main-axis set "When the inline axis of the flex
container matches its main axis" and the cross-axis set "When the inline axis of the flex container matches its cross
axis". For a column the two axes differ.

| An item | Where | Condition | Used for |
|---|---|---|---|
| **participates** | §8.3 `baseline`; §9.6 step 2 | `align-self: baseline`, no auto cross margin | its position on the line; the line's shared baseline, which is the largest distance of §8.3 |
| is **collected** | §9.4 step 2.1 | it participates, and its inline axis is parallel to the main axis | the cross size of its line |
| is a **source** | §8.5 | main-axis set: only if no item of the startmost line participates (step 1 comes first); then "the first such flex item in order-modified document order" that has a baseline set (step 3), else the startmost item, synthesized (step 4). Cross-axis set: always "the startmost/endmost flex item", synthesized if it has none (step 1) | the container's own baseline |

Two consequences that the pages of §5 show:

- Participation decides the shared baseline only with the main-axis set. With the cross-axis set the source is the
  startmost item whatever its alignment (row 1).
- An item that participates and is not collected can still have a baseline along the main axis, through an in-flow
  child that contributes one (Box Alignment 3 §9.1, block containers). It is asked, and synthesized only if it answers
  "none" (row 2).

### §4.2 The code at the base (read)

- `layout_items_cross` sends F3 to every item without a stated cross size and drops the outcome.
- `read_item_baselines` then reads the **stored** box of every item with `align == Baseline`, also in a column and with
  an auto cross margin. For an item with a stated cross size that box is not this call's.
- `compute_line_baselines` folds the participating items' distances from 0.0 if `ctx.horizontal`, else returns 0.
  `compute_line_cross_sizes` uses the result only if it is larger than 0, and repeats the filter.
- `cross_align_offset` aligns by baseline if `ctx.horizontal`, else at flex-start.
- `position_items` computes each position and sends F4 in one loop; F4's outcome is dropped.
- `layout_flex` takes its own baseline from `line_baselines[0]` if that is larger than 0, else from the first item's
  stored box, as its stored `content.origin.y` minus the container's.

`ctx.horizontal` is the physical main axis. By A it is exactly the condition under which alignment has answers to
compare, so it stays the condition of alignment. It is not the condition of §8.5, which asks for the container's
inline axis; in a horizontal writing mode the two agree.

### §4.3 The three functions

In baseline.rs. None sends a request or reads a component. K2 (flex) calls the same three.

```rust
/// Whether the container reads this item's baseline when it measures the item: the item participates
/// (Flexbox §8.3, §9.6 step 2) and the main axis is horizontal.
pub(crate) fn read_at_measuring(item: &FlexItem, ctx: &FlexContext) -> bool;                      // (NEW)

/// The startmost line's shared baseline as an offset in the content box: `Some` when the container has the
/// main-axis set (§8.5) and an item of that line participates. Zero and negative values are values.
pub(crate) fn shared_baseline(items: &[FlexItem], lines: &LineGeometry<'_>, ctx: &FlexContext) -> Option<f32>;  // (NEW)

/// The items the container's baseline can come from, in the order to ask, and the value to use if none has one.
pub(crate) fn sources(items: &[FlexItem], lines: &LineGeometry<'_>, ctx: &FlexContext) -> Sources;  // (NEW)
pub(crate) struct Sources { pub order: Vec<usize>, pub synthesized: Option<f32> }                  // (NEW)
```

| Container | `shared_baseline` | `sources` |
|---|---|---|
| horizontal writing mode, row (main-axis set) | the line's offset plus the largest distance among the participating items of the startmost line, each from its answer or synthesized | the items of the startmost line in order (the items are sorted by `order` already, read); synthesized: the bottom border edge of the first |
| horizontal writing mode, column (cross-axis set) | `None` | the startmost item alone; synthesized: its bottom border edge |
| vertical writing mode | `None` | none, and no synthesized value: the container answers "none" (A; §9, question 1) |
| no items | `None` | none (§8.5, main-axis step 5 and cross-axis step 2) |

Inside the crate a fourth, private function `collected` (NEW) is `read_at_measuring` and the item's writing mode being
horizontal. `FlexItem` gains that one fact from the item's style. `line_cross_sizes` sums the largest distance above
and below over the collected items of a line whenever there is one, and takes the largest outer cross size of the
others, and zero (§9.4 steps 2.1 to 2.3). `cross_align_offset` aligns every item for which `read_at_measuring` holds to
its line's shared baseline; the item with the largest distance is flush, also when that distance is negative.

**Where the baselines come from.** `layout_items_cross` keeps the baseline of F3's outcome for an item with
`read_at_measuring`. Such an item with a stated cross size gets one request there, a probe at offset 0, built by
`placing_input` (NEW), the function that builds F4's input: the same sizes and the same definiteness. The definitive
container reads a source's baseline from the outcome F4 returns. Until K2 (flex) a probe places too and reads the same
way.

### §4.4 The split of `position_items`

`item_placements` (NEW) returns, for every item of every line, its margin-box position, its used margins and its size:
the arithmetic of today's loop, unchanged. `place_items` (NEW) sends F4 with `placing_input` for each and returns the
outcomes. `layout_flex` calls the first, then the second. The container's baseline is a source's baseline plus its
placement's block offset, with the margin, border and padding before its content box: the cross position in a row, the
main position in a column. A relative offset is not in a placement, so it no longer moves the baseline (row 4).

### §4.5 What an answer without an axis allows

It allows everything in which the baseline needed is horizontal: alignment and line sizes on a horizontal main axis,
for items of any writing mode, and the own baseline of a container in a horizontal writing mode, row or column. It does
not allow alignment on a vertical main axis (items in a vertical writing mode in a column, which the specification
collects; every item of a row in a vertical writing mode), nor the own baseline of a container in a vertical writing
mode. There this unit synthesizes or answers "none" and never passes a number across axes. The receiver is the axis
slot (§8).

## §5. The difference, page by page

All numbers derived, not run. "Baseline row" is a row with `align-items: baseline` in a horizontal writing mode; text
has its baseline 15px below its top.

| # | Page | Specification | Main | This unit |
|---|---|---|---|---|
| 1 | a column with `align-items: baseline` and two text blocks 300px wide, as an item of a baseline row | cross-axis set: the first block's text baseline, 15 | right | unchanged; test |
| 2 | a `vertical-rl` item that holds a horizontal block of text, beside text, in a baseline row | the item participates with the baseline of its child (Box Alignment 3 §9.1); the texts align | right | unchanged; test |
| 3 | a baseline row with an item of `height: 40px` holding text, and a text item | the item's baseline of this layout, 15 | the box a layout of another size left, or none: then its bottom edge, 40, and the text item sits 25px lower | 15, from one request |
| 4 | a row with `align-items: center` whose first item has `position: relative; top: 10px`, as an item of a baseline row | the first item's baseline at its static position | 10px lower (the stored position; the umbrella's reading, not read again here) | the static position |
| 5 | a row with `align-items: center`, an empty block 30px high and then text, as an item of a baseline row | §8.5 step 3: the text's baseline | none; the outer row synthesizes the row's bottom edge, 30 | the text's baseline, 15 plus its offset |
| 6 | the same row, or a column, with the empty block alone | steps 4 and cross-axis 1: synthesized from the first item, its bottom edge, 30 | none (the same 30 here; with padding below the item the two differ by it) | 30 |
| 7 | a baseline row with two text items of `height: 20px`, `margin-top: -30px` and `-20px` | distances −15 and −5; the shared baseline is −5: the first item moves 10px down | both baselines at 0, 5px lower; the row's own baseline 0 | −5; the row's own baseline −5 |
| 8 | a baseline row with one empty item of `height: 0` | the shared baseline is 0, synthesized | none | 0 |
| 9 | a baseline row with an empty `vertical-rl` item 100px high and a 20px text item | the first is not collected: the line is 100 high, and the text, aligned to the first's bottom edge, overflows by 5 | the line is 105 high | 100 |
| 10 | a flex container in a vertical writing mode, as an item of a baseline row | its baseline set is vertical; it has no horizontal one | a number: the first item's, or one folded along the physical main axis | "none"; the outer row synthesizes its bottom edge (§9, question 1) |
| 11 | a row with `align-items: center` whose first item is a `vertical-rl` table | the table has no horizontal baseline | the table answers a number for the other axis, and the row takes it | left: the answer is the table's. The axis slot (§8) |
| 12 | a baseline item with `visibility: collapse` | §9.4 step 4: in the second round collapsed items are ignored "entirely", except for the strut | it is read and aligned as any item | left: `#11-flex-collapsed-item-strut-second-round`. The one round the code makes takes the strut from the same line sizes, so leaving the item out here would change the strut |
| 13 | a baseline row with `flex-wrap: wrap-reverse` | distances are measured from the cross-start edge, the bottom there | from the top | left: `#11-row-flex-wrap-reverse-cross-start-alignment`, which turns every cross-start alignment of such a row; the baseline is one of them |
| 14 | a column with `align-items: baseline` and items in a vertical writing mode | they are collected and aligned by their vertical baselines | at flex-start | left: the axis slot. No formatter answers that baseline |

Rows 3, 7 and 8 are defects main has (the first is the slot's own). Row 9 is the condition on the inline axis that
§9.4 step 2.1 has and the code lacks. Rows 11 to 14 stay as on main.

## §6. Tests

| Test | Shows | Where | PR |
|---|---|---|---|
| every existing test of the flex crate and of elidex-layout | unchanged values outside §5, rows 3 to 10 | — | FB-1: none moves. FB-2: only tests of those rows |
| P-split | `item_placements` gives, for every item, the position F4 was sent to on main: a table of row, column, both reverses, wrap, `wrap-reverse`, auto margins on each axis, each `justify-content`, rtl | elidex-layout-flex | FB-1 |
| rows 1 and 2 | the pages, with the positions and the outer row's line size of main | elidex-layout (real dispatch) | FB-1, before any change |
| rows 3 to 10 | each page with the number of its last column; row 3 after an earlier pass at another size | elidex-layout | FB-2 |
| rows 11 to 14 | each page pinned at main's value, with its slot in the test's name or comment | elidex-layout | FB-2 |
| T-functions | the table of §4.3, per container kind, with a participating item first, later, on a second line only, with an auto cross margin, and none; `order` reversed | elidex-layout-flex | FB-2 |
| T-no-stored | a baseline row laid out twice with an item's size changed between: every baseline is the second layout's. And the crate's production code has no `get::<&LayoutBox>`: a source test over its files | elidex-layout-flex | FB-2 |
| T-requests | the functions send nothing: the count of requests of a baseline row equals its items' measuring and placing calls plus one per participating item with a stated cross size | elidex-layout, with the existing `TRACK_*` counters | FB-2 |

Supported surface: Flexbox §8.3 and §8.5 on a horizontal axis. No WPT subset is added; the flex baseline directories
are run by the WPT gate when that gate exists.

## §7. Pull requests, files and size

| PR | Content | Changes a result | Production / tests, lines (estimate) |
|---|---|---|---|
| **FB-1: positions apart from placing** | §4.4: `item_placements`, `place_items`, `placing_input`; F3's and F4's outcomes kept instead of dropped. The baselines are still read as today. Tests of rows 1 and 2, P-split | no | 120 / 200 |
| **FB-2: the three functions** | §4.3: the functions, `collected`, the one request for a stated cross size; `read_item_baselines` and both stored reads go; the tests of §5 | rows 3 to 10 | 150 / 350 |

Files: elidex-layout-flex algo.rs (587 lines), baseline.rs (62), lib.rs (606), helpers.rs (284, the item's writing mode
into `FlexItem`), tests/baseline.rs (600); elidex-layout tests. None is over 1000 lines (`wc -l` at the base). The
row-height PR (branch `layout-row-flex-auto-height-limits`) changes lib.rs and algo.rs near the container's cross size;
whichever lands second rebases.

Order: FB-1, FB-2, then K2 (flex). The grid half of the slot is another unit, before K2 (grid).

## §8. Slots

- `#11-flex-grid-baseline-fallback-reads-stored-box`: FB-2 closes the flex half. To append: "Flex half closed by
  docs/plans/2026-12-flex-baselines.md: the three functions of its §4.3; results changed on the pages of its §5, rows
  3 to 10."
- `#11-flex-collapsed-item-strut-second-round`, to append: "A collapsed item with `align-self: baseline` is read and
  aligned in the one round (docs/plans/2026-12-flex-baselines.md §5, row 12); the second round leaves it out."
- `#11-row-flex-wrap-reverse-cross-start-alignment`, to append: "Baseline distances are measured from the top in a
  `wrap-reverse` row (the same plan, row 13)."

**New, a draft: `#11-baseline-answer-has-no-axis`** — Owner Layout, Re-eval-date 2027-02-28 (proposed).

> **Defect** (CSS Box Alignment 3 §9.1: "Each box, for a given axis, has potentially a first baseline set"). A baseline
> answer is one number, the offset of a horizontal baseline from the top of the content box. A baseline along a
> vertical axis has no carrier. So: (1) on a vertical main axis flex items are not aligned by baseline and none is
> collected (Flexbox §8.3, §9.4 step 2.1): a column with items in a vertical writing mode, and every row in a vertical
> writing mode; (2) a flex container in a vertical writing mode has no own baseline to give (§8.5), and since
> docs/plans/2026-12-flex-baselines.md answers "none" where main gave a number of the other axis; (3) a table in a
> vertical writing mode answers a number as if its rows were horizontal, and a flex row takes it for its own baseline.
> Page: `writing-mode: vertical-rl` on a row with `align-items: baseline` and two items of different font sizes; their
> baselines are not aligned (derived, not run). Why later: every formatter's answer needs the axis, a feature of its
> own, and no page in a horizontal writing mode without orthogonal items is affected. Trigger: the first PR that gives
> a baseline answer an axis, or a PR on flex or tables in a vertical writing mode.

## §9. Open questions

1. **A flex container in a vertical writing mode answers "none"** (row 10). Recommended. Basis: the specification (§8.5
   defines its set along its inline axis only) and invariant A. The other choice keeps main's number, which belongs to
   no axis the asker can mean. It changes a result on pages with a vertical flex container inside a baseline context.
2. **The names K2 (flex) uses.** Its plan at 8cbc053ef calls the first function `read_for_size`. Here it is
   `read_at_measuring`, since row 2's item is read for a position and not for a size (the umbrella's §5.2, point 2,
   names both reasons). Recommended: the one check of that plan takes this name. Its invariant B holds for these items
   too: `stretches()` is false for every item aligned by its baseline (read).
3. **`placing_input` is made here**, in FB-1, where that plan marks it as its own new function. Recommended: here,
   since the request for a stated cross size needs it first.
4. **The axis slot** is a draft: the coordinator registers it or names the slot that has the defect. No registered slot
   was found to hold it (the K2 plan's check, PM records).
5. **Row 9 changes a line size** that main has by the rule it applies. It is in this unit because `collected` would
   otherwise differ from §9.4 step 2.1 on purpose. If the coordinator wants no change of size here, `collected` equals
   `read_at_measuring` in FB-2 and row 9 joins the axis slot.

## §10. What was checked, and what was not

- **Read at 39f971d25** (equal to the base in this crate): lib.rs, baseline.rs, algo.rs from `layout_items_cross` to
  the end, of the flex crate. `Dimension` and the absence of a last-baseline value in `AlignItems`.
- **Specification**, by `.claude/tools/webref body`: css-flexbox-1 `align-items-property`, `flex-baselines`,
  `cross-sizing`, `layout-algorithm`, `definite-sizes`; css-align-3 `baseline-export`, `baseline-rules`.
- **Taken from a review and not read here**: that rows 1 and 2 are right on main (the check of the K2 plan, PM 3007);
  that a vertical table answers a number (row 11); that a stored position includes a relative offset (row 4).
- **Not read**: helpers.rs (`collect_flex_items`), where the item's writing mode is to be taken; the existing tests in
  tests/baseline.rs beyond their names; which of them pin a value of rows 3 to 10.
- **Not run**: any build, test or measurement. Every number of §5 is derived.
