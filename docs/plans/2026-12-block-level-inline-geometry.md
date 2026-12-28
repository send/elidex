# One rule for the inline size and margins of a block-level box

Layout · slot `#11-block-level-inline-geometry-per-formatter` (PM 2806) · draft 2 (after the independent review, PM 2822), 2026-12-23 · base 553b5ff97

"Measured" is a test run at the head of §1, "read" is from the source at the base, "derived" is worked out and not run. CB is
the containing block. **F**, the free space, is the CB's inline size less the border box and the margins that are not `auto`.

## §1. The defect, measured

A 1200px block holds one box per formatter, laid out by `layout_tree`. Values are x and width of the border box.

| Case (spec value) | block | flex | grid | table | multicol |
|---|---|---|---|---|---|
| `max-width: 800px; margin: 0 auto` (200, 800) | **0**, 800 | **0, 1200** | **0, 1200** | not asked (its `auto` width is its content's) | **0**, 800 |
| the same with `width: 1000px` (200, 800) | ok | **0, 1000** | **0, 1000** | **0, 1000** | **0**, 800 |
| `width: 800px; margin: 0 auto` (200, 800) | ok | **0**, 800 | **0**, 800 | **0**, 800 | **0**, 800 |
| `width: 100px; min-width: 300px` (0, 300) | ok | 0, **100** | 0, **100** | 0, **100** | ok |
| `width: 1300px`, left margin `auto`, right 50px (0, 1300) | **−150**, 1300 | ok | ok | ok | ok |

Bold is wrong. Head 2d26c2828 (tests only, on main 553b5ff97), rustc 1.99.1, `cargo test -p elidex-layout --all-features --lib
block_level_inline`: 5 tests, all red; the same values at 02ab20e23, before #1178 and #1181. A plain `width` with `margin: 0 auto` is centred for a block only.

Read: `layout_block_inner` skips the margin rule when the inline size is `auto`. Flex, grid and table call
`resolve_content_width`, which knows no limits, and never share out F. Multicol applies the limits but never shares out F.

**ECS check.** The answer is a pure function of style and layout input and ends in the `LayoutBox` component, as today.

## §2. Coupled invariants

- **S — Size.** The used inline size is the assigned one, or CSS 2 §10.3.3 with the limits of §10.4.
- **M — Margins.** The equation of §10.3.3 is solved with the size after the limits.
- **A — Assignment.** What the parent assigned (`UsedAssignment`) is taken as it is, and F is not shared out for it.
- **C — Containing block.** Which side gives way, and on which axis, is the CB's writing mode and direction.

| Pair | Required intersection |
|---|---|
| S × M | An unclamped `auto` size leaves F = 0 and `auto` margins 0; a clamped one leaves F, which M shares out. One pass: size, limits, margins. |
| S × A | An assigned size already carries the limits; the function does not apply them again. |
| S × C | The size is on the box's own inline axis (Writing Modes 4 §7.3, sizing phase). |
| M × A | An assigned margin is a value, not `auto`. A box out of block flow has all four assigned, or is `Independent`, or is inline-level. An assigned *size* alone does not stop M: a block-level image has one. |
| M × C | Solved only when the box's inline axis is the CB's. The CB's end side gives way. |
| A × C | None: assigned values are physical and final. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS2 §10.3.3 Block-level, non-replaced elements in normal flow | width not `auto`, sum larger than the CB | `auto` margins treated as zero | `inline_geometry` (NEW) | ✓ | yes |
| CSS2 §10.3.3 Block-level, non-replaced elements in normal flow | over-constrained; one `auto`; width `auto`; both `auto` | CB ltr; CB rtl | the same | ✓ | yes |
| CSS2 §10.4 Minimum and maximum widths: min-width and max-width | steps 1 to 3 | over max; under min; both | the same | ✓ | yes |
| CSS2 §10.3.4 Block-level, replaced elements in normal flow | size as inline replaced, margins as §10.3.3 | image; `<button>` | the same, `solved` | ✓ | yes |
| CSS2 §10.3.5 Floating, non-replaced elements | `auto` margins are 0 | float | not touched: `layout_float` assigns them | ✓ | yes |
| CSS2 §17.4 Tables in the visual formatting model | margins are the wrapper's, its width the grid box's border-edge width | block-level table; caption, whose CB is the wrapper | `layout_table` | ✓ | yes |
| CSS FLEXBOX 1 §9.2 Line Length Determination | step 3: base size without the item's limits | item with its own `max-width` | `collect_flex_items` | ✗ the other cases of step 3 are not touched | yes |
| CSS WRITING MODES 4 §8 The Principal Writing Mode | `direction` of the first body that is not `none` | `html`, `body`, containment | `principal_flow` (NEW), `flow_for_children` (NEW) | ✗ `writing-mode` on `html`'s own stacking: §7 | yes |
| CSS TABLES 3 §3.9.1 Computing the table width | stated width; used min-width | resolved `min-width` | `layout_table` | ✗ GRIDMIN, GRIDMAX, CAPMIN: §7 | yes |
| CSS SIZING 3 §3.1.3 Maximum Size Properties: the max-width, max-height, max-inline-size, and max-block-size properties | "all elements that accept width or height" | table | `layout_table` | ✓ | yes |
| CSS WRITING MODES 4 §7.1 Principles of Layout in Vertical Writing Modes | §10.3 on the vertical axis; left and right become start and end | parallel vertical CB | `inline_geometry` (NEW) | ✗ `sideways-lr`: §7 | yes |
| CSS WRITING MODES 4 §7.3 Orthogonal Flows | sizing phase; positioning phase | orthogonal box | the same | ✗ positioning phase: §7 | yes |
| CSS WRITING MODES 4 §8.1 Propagation to the Initial Containing Block | the principal writing mode, which §8 says includes `direction` | rtl root or body | `principal_writing_mode` | ✓ | yes |

**Breadth**: K=5 specs, M=13 entries (verified 2026-12-23 by preflight.py; numbers from `webref coverage-map`, prose from
`body`). **Split decision**: K≥4 recommends a split, and so does the edge-dense rule: PR 1 hands the CB's direction down,
PR 2 is the function (§6).

**§3.1 User-input touch audit.** Page CSS controls every value, as today. `resolve_margin`, `resolve_padding` and
`AxisSizing` remove NaN and infinities first (read).

## §4. Design

### §4.1 The function (crates/layout/elidex-layout-block, block/inline_geometry.rs, NEW)

```rust
pub struct InlineGeometry { pub size: f32, pub margin: EdgeSizes, pub in_block_flow: bool }   // content size on the box's inline axis; all four used margins; step 4

/// `pb`: the box's inline padding and border (none for a table with collapsed borders).
/// `solved`: a size the formatter worked out by another rule; the limits are already in it.
pub fn inline_geometry(style: &ComputedStyle, input: &LayoutInput<'_>, pb: f32, solved: Option<f32>) -> InlineGeometry
```

1. `margin` = `input.assigned.resolved_margins(style, input.basis.inline())`: `auto` is 0, percentages use the CB's inline size.
2. `space` = `containing.width`; in a vertical mode `available_height()`, or `containing.width` if that is indefinite. This is
   the block formatter's rule; grid's and multicol's own fallbacks go.
3. `size` = `solved`, or the assigned size, or `AxisSizing::constrained` of the preferred size, where `auto` is `space` less margins and `pb`, at least 0.
   A table does not fill its space: its `auto` inline size is that of its columns and captions, at most the space and at least
   their minimum, in every writing mode (CSS Tables 3 §3.9.1). The table formatter hands that size over as `solved`.
   The space of an `auto` table is the containing block less margins, border and padding: §3.9.1 does not name the margins, and
   they are those of the wrapper box (CSS 2 §17.4).
4. Return `margin` as it is if any of these holds: the box is not block-level; its context is not `NormalFlow`; its inline
   axis is not the CB's; both inline margins are assigned; the size came from `space` (not `solved`, not assigned, not stated) and neither the
   limits nor the floor of 0 changed it.
5. Otherwise solve §10.3.3. If F < 0, `auto` margins become 0. One `auto` margin left: it is F. Two: F/2 each. None: the
   margin on the CB's end side becomes what closes the equation.

`in_block_flow` is true when none of the first four conditions of step 4 holds: only then does an `auto` size fill the space
(CSS 2 §10.3.3). This is the one place that decides it; a formatter whose `auto` size is otherwise that of its content reads the field.

Step 4's last condition keeps the bits of an unclamped box: the equation holds already, and solving it could only add
rounding. It asks where the size came from, not whether `width` is `auto`: a block image with `width: auto` has a solved
and assigned size of 800px, and its `auto` margins still centre it.

**Who reaches step 4 while measuring** (read): a cell's two column probes (table helpers.rs) and the first layout of a
positioned box have the default context and nothing assigned, so they are treated as boxes in flow. Both read sizes only,
and the margins of the final layout are assigned. Cells, floats, items, inline-level boxes and spanners are told apart by
an assignment or the context.

**A flex item's base size** (CSS Flexbox 1 §9.2 step 3) is measured without the item's limits on the main axis; the
container applies them afterwards. `UsedAssignment` gets `limits_by_parent: Size<bool>` (NEW), false by default: on an axis
where it is true, `constrained` is skipped. The base-size probe of `collect_flex_items` sets it on the main axis. Today a
block or multicol item is measured with its own limits, which is wrong already; without the flag this unit would spread
that to flex, grid and table items. The probe of the automatic minimum keeps the limits: §4.5 caps that size by the maximum.
In a column the one measurement gives the base size and the size of the content (`measured`, from #1210), so it sets the flag
for the height. An `auto` column then grows from the right base: two items with 100px of content and `flex-grow: 1`, the first
with `min-height: 300px`, make it 600 high (Flexbox 1 §9.9.1.1, decision D8 of the intrinsic contribution plan), not 400.

### §4.2 What each formatter passes, and what goes

| Formatter | Passes | Stops doing |
|---|---|---|
| block | `solved` = the replaced size on the inline axis | `inline_extra`, `inline_auto`, `start_dim`/`end_dim`, the two `AxisSizing` calls, the margin branch |
| multicol | nothing extra | its `content_inline` closure |
| flex | nothing extra; the size is the height in a vertical mode. There an `auto` height is `size` where `in_block_flow` holds and the available height is known, else that of the content | `resolve_content_width`. An `auto` height in an orthogonal flow stays content-sized (§7), or it would become as tall as the CB is wide |
| grid | nothing extra | `resolve_content_width`; the vertical branch's own `AxisSizing` call |
| table | `pb` after border collapsing | both `resolve_content_width` calls. In a vertical mode it read `width` for the inline size and `height` for the block size; both now read their own axis |
| table caption | the caller passes the wrapper's inline extent, the table's border box on its inline axis, and its start edge (CSS 2 §17.4), for captions above and below, in the wrapper's axes | `width_only(content_width)` from the content box's start, in both writing modes. The block-axis place stays as today (§7) |
| table cell (`ItemContext::TableCell`, and the measuring pass before it) | called through the cell's formatter. The rule does **not** apply: the table assigns the inline size and four zero margins (Tables 3 §3.6.1), so the function returns them, and step 4 ends there | nothing; `cell_box::assignment` stays the one place for a cell's box |
| positioned | not a caller | its last layout assigns the margins it worked out, so that a positioned box is not taken for one in flow |

**Who else reads `in_block_flow`** (read). Grid does not need it: `layout_grid` takes `size` for an `auto` inline size in every
context, as on main, and has no content-sized branch to choose; who wants the content's size assigns it (a fit, a grid area).
Table does not need it for the same reason: `layout_table` takes `size` in every context, and the one exception, an empty
vertical table with `auto` height (§4.1 step 3), is 0 high in block flow as well.

**The cross size of a flex item** (CSS Flexbox 1 §9.4 step 7). `layout_items_cross` asks for `FitContent` where an item is not
stretched and its own inline axis is the cross axis of the container, in every writing mode of either.

**Deleted**: `apply_margin_auto_centering`, `resolve_content_width`, `constrain_empty_extent` (its body is what
the `constrained` method of `AxisSizing` does). After PR 2 `git grep -nE 'apply_margin_auto_centering|resolve_content_width|constrain_empty_extent' -- crates`
finds nothing. In a vertical mode the physical width is a block size: grid takes `definite_content_size`; flex too, and
where that is indefinite it keeps today's available width, written at that one place (§7).

### §4.3 The containing block's direction (PR 1)

`PercentageBasis` already carries the CB's `writing_mode`. The field becomes `flow: WritingModeContext` (existing type, mode
and direction), and `new` and `from_size` take it, so no caller can leave the direction out. The `viewport_mode` field of
`ScrollLimits` becomes `viewport_flow`, and `containing_block_mode` returns the same type.
Constructor calls: 23 in production code and 56 in tests, `horizontal` included, which stays as it is (verified 2026-12-23 by `git grep -cE 'PercentageBasis::(new|from_size|horizontal)\(' -- crates`).

**The root.** The principal writing mode takes `direction` from the first `body` child of `html` whose `display` is not
`none`; it is the used value on `html` itself and on the ICB (Writing Modes 4 §8, §8.1). So:

- `principal_writing_mode` becomes `principal_flow` (NEW) and returns both. It tests `display` while searching; today it
  takes the first body and then gives up if that one is `none`.
- A formatter that builds its children's basis asks `LayoutInput::flow_for_children(dom, entity, style)` (NEW): the box's
  own mode and direction, except that for the Document and its root element the direction is `viewport_flow`'s. One place
  for screen and print: in print the Document goes through `layout_block_inner` with a default style, which would lose it.
- The mode half keeps today's behaviour: `html` stacks and hands down its own computed mode, not the body's. That is a
  defect of its own, because the stacking axis of `html` changes with it: `#11-root-used-writing-mode` (§7).

Nothing solves margins with the direction before PR 2, so PR 1 changes no box. Its tests read the basis that a child gets.

### §4.4 Decisions where the text is silent or leaves a choice

| Point | Decision | Ground |
|---|---|---|
| `auto` size with margins and padding wider than the CB | size 0, then over-constrained: the end margin closes the equation | [spec] §10.4 step 3: a negative width is below `min-width: 0`, so §10.3.3 is applied again with width 0 |
| `max-width` on a table | applied to the resolved width | CSS 2 §10.4 calls it undefined; [spec] CSS Sizing 3 §3.1.3 applies it to every element that accepts `width` |
| The CB's inline size when `containing` and `basis` differ | `containing` | [spec] none; as today. In normal flow they are equal. The float unit, which narrows `containing`, must centre in the CB (its §4.4): it passes the CB's size separately or shifts (interface note for its PR B) |

## §5. Cases

CB 1200px, ltr, no padding, unless stated. "All" is the five formatters; a table row gets a stated `width` where its `auto`
width would measure the content. "Red" and "guard" are for main: measured where the cell names §1, else derived.

| # | Case | Expected | Spec | Main |
|---|---|---|---|---|
| 1 | `max-width: 800px; margin: 0 auto`; and with `width: 1000px` (table: only this) | x 200, width 800 | §10.4 step 2 | see §1 |
| 2 | `width: 800px; margin: 0 auto` | 200, 800 | §10.3.3 | see §1 |
| 3 | `width: 100px; min-width: 300px`; with `max-width: 100px` and `margin: 0 auto` as well | 0, 300; 450, 300 | §10.4: step 3 comes last; Tables 3 §3.9.1 | see §1; the first red: flex, grid, table; the second red except block |
| 4 | an rtl `div` as CB, ltr box, `width: 800px`; and ltr CB, rtl box (neither is `body`, whose direction propagates) | x 400; x 0 | §10.3.3, CB's `direction` | red: all; block |
| 5 | screen and print: `html` ltr, `body` rtl, no margins. (a) `body` 800px wide, holding a block 300px wide; (b) `html` 800px wide; (c) the first body `display: none`, the second rtl, as (a) | (a) body x 400, block x 900; (b) html x 400; (c) as (a) | Writing Modes 4 §8, §8.1 | (a) guard on main for the body, a step that hands down `html`'s own direction breaks it; (b), (c) red |
| 6 | F < 0, both `auto`, `width: 1300px` | margins 0 and −100; rtl −100 and 0 | §10.3.3 | ltr: block guard, others red (margin); rtl red: all |
| 7 | F < 0, `width: 1300px`, left `auto`, right 50 | left 0, right −100 (ltr: the 50 is ignored); rtl left −150, right 50 | the same: `auto` is 0, then over-constrained | see §1 |
| 8 | F < 0, left 50, right `auto` | left 50, right −150; rtl left −100, right 0 | the same | ltr: block guard, others red (margin); rtl red: all |
| 9 | F < 0, none `auto`, left 10, right 10 | 10 and −110; rtl −110 and 10 | over-constrained | ltr: block guard, others red (margin); rtl red: all |
| 10 | F > 0, one `auto` (start), end 50, `max-width: 800px` | 350 and 50 | §10.3.3 | red |
| 11 | `min-width: 1300px`, `margin: 0 auto` | 0, 1300; end margin −100 | §10.4 step 3 | red |
| 12 | block image with a natural width of 800px and `width: auto`; block image or `<button>` with `width: 800px`, or capped at it by `max-width`; `margin: 0 auto` | 200, 800 | §10.3.4 | guard |
| 13 | vertical-lr parent 1200 high, `max-height: 800px; margin: auto 0` (table: `height: 1000px` as well) | y 200, height 800 | Writing Modes 4 §7.1 | red |
| 14 | the same parent, `auto` height (no table: its `auto` size is its content's) | 0, 1200 | §7.1 | red: flex |
| 15 | vertical-lr box in a horizontal CB 900 high, `height: 300px; margin: auto 0` | y 0: `auto` margins are 0 on the CB's block axis (CSS 2 §10.6.3) | §7.3 | red: block (y 300), table (height 1200) |
| 16 | the same box, `width: 300px; margin: 0 auto` | x 450 | §7.3, positioning phase | red, stays: §7 |
| 17 | float, inline-block, inline-flex, abspos with `max-width: 800px; margin: 0 auto` | `auto` margins 0 (abspos: its own equation) | §10.3.5 | guard |
| 18 | flex item and grid item (a block; a flex container) with `margin: 0 auto` and `max-width` | as assigned; layout counts (`TRACK_TOTAL`) unchanged | not §10.3.3 | guard |
| 18a | row flex container 600px wide: an item that is a grid with one 600px column, `max-width: 400px; min-width: 0`, beside an item `width: 300px; min-width: 0`; the same with a block item holding a 600px block | base sizes 600 and 300, so the items shrink 2 : 1 to 400 and 200 (400 is the limit of the first, 200 what is left: #1235) | Flexbox 1 §9.2 step 3, §9.7 | red: all; grid and flex 333.33 and 266.67, block and multicol 342.86 and 257.14 (their base size is 400) |
| 18b | vertical-lr and -rl column flex container 300 x 600, `align-items: flex-start`; an item with the same mode, `width: 80px`: empty with `min-height: 100px`; with content 50px high, with and without that minimum | height 100; 100, 50 | Flexbox 1 §9.4 step 7 | flex guard; red: block and grid (600), table (80) |
| 18c | repair: a horizontal row flex container 600px high, `align-items: flex-start`, with a vertical-lr block item with content 50px high; the same with the axes exchanged, 300px wide | height 50 (the item filled the container); width 50 | Flexbox 1 §9.4 step 7 | red: 600; 300 |
| 18d | vertical-lr grid 600px high with `auto` columns, whose item is a vertical-lr flex container with content 50px high, `justify-self: start` and `auto`; a float of that kind in a vertical-lr block 600px high | column and item 50; float 50 | Grid 2 §12.5; §10.3.5 | guard |
| 18e | horizontal flex and grid containers: float; abspos with `left: 0`; grid item in a 400px column, `justify-self: auto` and `start`; content 10px wide | widths 10; 10; 400 and 10 | §10.3.5; §10.3.7; Grid 2 §6.2 | guard |
| 19 | `margin: 0 10%; padding: 0 5%; max-width: 600px`; row 1 with `box-sizing: border-box` and padding 20 | x 120, border box 720, end margin 360; 200, 800 | §10.3.3; Sizing 3 §3.3 | red (block: end margin; x) |
| 20 | multicol spanner with `max-width` and `auto` margins | centred in the container | §10.3.3 | red |
| 20a | caption, above and below: `max-width: 600px; margin: 0 auto` in a table of content width 800, `padding-left: 100px`, separate borders of 0; the same in a vertical-lr table with `height: 800px`, `padding-top: 100px` and `max-height: 600px; margin: auto 0` | 150 from the table's border edge | CSS 2 §17.4, §10.3.3 | red |
| 21 | paged: row 1 broken over two pages | x 200 on both | §10.3.3 | red |

**The PM's note** ("`auto` margins are 0 when the free space is negative") holds for the first half of the rule only. The text
says they are "for the following rules, treated as zero", and the next rule then changes the CB's end margin (rows 6 to 8).

**Existing tests that change** (found by reading the layout tests that set `auto` margins, a limit, `rtl` or a vertical mode):
`rtl_overconstrained_both_auto_negative` and `rtl_overconstrained_no_auto` (block/tests/height_replaced.rs) set `direction` on
the box and lay it out in an ltr CB. They keep their values with an rtl CB. `formatter_width_uses_available_space_only_for_auto`
(block/tests/width.rs) calls the deleted function and moves to the new one. The table tests in a vertical mode get 300, not
400, as inline size; none asserts the number. In PR 1 only constructor arguments change. `viewport_uses_the_principal_writing_mode` and
`fixed_children_share_one_principal_mode_scan` (elidex-layout tests/references.rs) follow the renamed function.

**Anonymous boxes and probes.** Anonymous block runs reach no formatter; an anonymous table has initial margins and limits,
so step 4 returns at once. Flex and grid probes are `Independent`, and the readers of a cell's or a positioned box's probe
take the content size only (read), so a margin cannot change a measure. The size of a flex, grid or table probe now obeys
the container's own limits, except on an axis marked `limits_by_parent` (§4.1).

**Cost.** One call per box, on the style the formatter has loaded: no style read, no walk, no layout, no allocation.

## §6. Commits, files, order

| | Commit | Files (under crates/layout) | Lines, production / tests |
|---|---|---|---|
| — | this branch: the tests of §1, then this plan | elidex-layout tests/block_level_inline.rs (NEW) | 0 / 140 |
| PR 1 | the CB's flow in `PercentageBasis` and `ScrollLimits`; `principal_flow`, `flow_for_children` | the five crates; the paged builder of elidex-render passes the value through | 90 / 120 |
| PR 2a | the other rows of §5, red | block_level_inline.rs; the unit tests of the function beside it | 0 / 300 |
| PR 2b | the function; block and multicol use it; positioned assigns its margins | block/inline_geometry.rs (NEW), block/mod.rs, block/margin.rs, positioned/layout.rs, multicol lib.rs | 110 / 20 |
| PR 2c | flex, grid and table use it; the three functions of §4.2 go | flex, grid, table lib.rs, flex helpers.rs (the base-size probe), table helpers.rs, helpers.rs | 80 / 30 |

The red commit is not pushed alone: it lands with PR 2, squashed.

**Order and conflicts** (read 2026-12-23). #1178 and #1181 are in the base. Two of their lines are touched: `establishes_bfc`
gets `basis.writing_mode`, which PR 1 renames, and the float frame in `layout_block_inner` reads `left` and `top`, which stay.
`layout-intrinsic-entry-pr` (68f9e2a58, plan only at that sha, work in progress on top) lands first. It changes the callback
parameter of every formatter: the signatures conflict, the hunks here do not. This branch takes main before PR 1. The float unit's PR A reads the inline-start margin in `layout_block_inner`: after this unit
it is `InlineGeometry::margin` (NEW). Its B2 lets an `auto` table grow to its columns: it calls the function again with `solved`.

## §7. Left out

Checked by name in the defer ledger, 2026-12-23. Owner of every proposed slot: Layout.

| What | Slot |
|---|---|
| A table never narrower than its columns and caption (GRIDMIN, CAPMIN), and its content-sized `auto` width | Done after this plan by the PR of `#11-auto-width-table-fills-container`, the stated width below GRIDMIN included: step 3 of `inline_geometry` above |
| Orthogonal boxes: `auto` margins on the CB's inline axis need the box's block size, so they are solved after its layout (row 16); the `auto` inline size is fit-content (Writing Modes 4 §7.3.2, §7.3.3), which needs the measure | `#11-orthogonal-flow-auto-margins-and-size` (registered, PM 2820). Re-eval-date 2027-02-28, Trigger: PR 4 of the intrinsic plan lands |
| A flex container in a vertical mode takes the available width as its `auto` block size, not that of its lines | `#11-vertical-flex-auto-block-size` (registered, PM 2820). Re-eval-date 2027-02-28, Trigger: PR 5 of the intrinsic plan |
| A column flex container takes its cross size from its items unless its `width` is stated, so `align-items: center` centres nothing (Flexbox 1 §9.4 step 2: the line has the container's definite cross size). Measured at 02ab20e23 with a test that is not committed: a 100px item in 1200px is at x 0, not 550 | `#11-column-flex-cross-size-from-items` (registered, PM 2820). Re-eval-date 2027-01-31, being fixed on branch `layout-column-flex-cross-size`. §8 |
| `html` lays out and stacks with its own computed `writing-mode`, and hands it down, although its used value is the body's (Writing Modes 4 §8); in print the Document does the same with the initial value | `#11-root-used-writing-mode` (registered, PM 2824). Re-eval-date 2027-02-28, Trigger: PR 1 of this plan lands |
| A caption is stacked inside the table's padding and border on the block axis: the table's `LayoutBox` stands for the wrapper and the grid box at once (CSS 2 §17.4) | `#11-table-caption-inside-grid-box` (registered, PM 2824). Re-eval-date 2027-02-28, Trigger: the next PR on table captions |
| `getComputedStyle` gives the computed margin, not the used one (CSSOM §9) | `#11-getcomputedstyle-resolved-value-used-geometry` (exists) |
| `WritingModeContext` treats `sideways-lr` like `vertical-lr`, so its start side is wrong here as well | `#11-float-edges-in-reversed-directions` (widened to it, PM 2820) |

## §8. Decided by the PM

- The column flex defect of §7 is its own PR, started from main before this unit (PM 2820). PR 2c changes only the value it
  reads.
- PR 1 starts once the root's direction (§4.3) is in this plan. One code gate, on PR 2's head (PM 2822).
