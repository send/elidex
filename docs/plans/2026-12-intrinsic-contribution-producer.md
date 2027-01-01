# One producer of min-content and max-content contributions

Layout · PM 2074, 2103, 2104, 2107, 2113, 2152, 2159 · slot `#11-intrinsic-contribution-producer` (with
`#11-auto-width-table-fills-container`, `#11-inline-atomic-intrinsic-contribution`,
`#11-direct-text-in-flex-and-grid-not-an-item`) · planning base 043d3d59e, revised against main dabc0feb6 (PM
2712) · umbrella plan, with PR 0 (§6.5, landed) and PR 1 (§7) in detail

Words used here are the specifications': *min-content contribution*, *max-content contribution*, *outer size*,
*atomic inline*, *shrink-to-fit*. "The measure" means the code that returns the sizes of a box (§5.1).
"Read" marks a fact taken from the source at the planning base, or at dabc0feb6 where a line describes main
after PR 0, #1131 and II-1 (§11). "Measured" marks a number someone ran; its
source is named. "Derived" marks a number worked out from the code and a specification, and not run. Nothing
was run for this memo.

## §1. Purpose and order

Every formatting context needs the min-content and max-content contributions of the boxes inside it. Today
each one gets them its own way, and several get them wrong:

- Block and inline content: `compute_intrinsic_sizes` in crates/layout/elidex-layout-block/src/intrinsic/mod.rs
  walks the tree, but its inline part counts text only.
- Floats and absolutely positioned boxes: a second recursive walk, `max_content_width` in
  crates/layout/elidex-layout-block/src/block/children/helpers.rs. It has no min-content.
- Grid tracks, flex items and table columns during layout: each lays the child out at 1px and at a large width
  and reads the box that comes back. A child with `width: auto` fills what it is given, so the large probe
  returns the probe. In a 1024px viewport a flex row with `gap: 20px` and two auto-width links gives each
  link 502px, and a grid with `grid-auto-flow: column; justify-content: start` gives each auto column 1024px
  (measured at a5b82ee75, handoff/layout/direct-text-items.md).
- Tables have a third walk, `compute_table_intrinsic`, used only for `inline-table` and for tables as items.

The goal is one measure: one entry that answers two questions about a box on an axis (its content sizes and
its contribution, §5.1), one rule for a box's own sizing properties, one content measure per formatting
context, and one shrink-to-fit function. Every caller in §4 uses it, and the other measures are deleted (§5.3).

The program is eight units. PR 1 to PR 5 keep the numbers of PM 2074, so earlier records that say "PR 2"
still mean the tables. PR 0 was split off PR 1 after its plan review. The two other units have names, not
numbers: **the entry PR** and **the text-item PR**. No other name is used for a unit in this memo.

| Order | Unit | Rows (§4) |
|---|---|---|
| 0 | **PR 0**: replaced box sizing, both axes by one solver (§6.5); landed as #1077 (b62a5e9c1) | R |
| 1 | **PR 1**: the box rule, the two questions, and atomic inlines in the inline measure | 10, B |
| 2 | **The entry PR**: the measure entry handed down beside the layout entry; no change of behaviour (§5.2) | none |
| 3 | **PR 5**: flex | 7, F |
| 4 | **PR 4**: grid, the block-extent question and orthogonal boxes below an atomic (§7.2) | 1, 2, G, 3/4 |
| beside | **G2 of docs/plans/2026-12-grid-block-size.md**: the limits of a vertical grid | 5 |
| 5 | **PR 2**: tables | 6, 11, T, T2 |
| 6 | **PR 3**: floats and absolutely positioned boxes | 9 |
| beside | **The text-item PR**: direct text in a grid or flex container (§6.4) | 8, F1 |

The order with the work outside the program was II-1, L1's first font PR, PR 0, PR 1, the entry PR, then
II-2 and PR 5 (§10.1 D21). II-1 (#1157), L1's first font PR (#1100) and PR 0 (#1077) are on main, so what is
left is PR 1, the entry PR, then II-2 and PR 5. The order 5 → 4 → 2 → 3 is by what pages show
(§10.1 D19): auto-width flex items at 502px are the worst layout defect known on ordinary pages. PR 3
may go directly after the entry PR if the units before it cannot go yet (§10.1 D17). The text-item PR is
not in the chain: it comes after II-1 and L1's first font PR, both now on main, and this memo recommends
it before PR 5 (§6.4). Each unit starts when its predecessors outside the program are in (§6.1). Each unit
gets its own plan and its own `/elidex-plan-review` before code, except PR 1, whose plan is §7 of this
memo, and PR 0, which had a code gate only (§6.5).

## §2. Coupled invariants

- **A — Same boxes.** The measure counts the boxes layout places, and no others: the same child list, after
  the same fixup, with the same exclusions (`display: none`, out-of-flow boxes, white space that collapses away).
  It takes each box for the same kind of formatting context as layout does (§5.2). Each box is counted
  once: a block-level child by the block walk, an inline-level one by the inline measure of its run (§7.1(d)).
- **B — Box rule.** A contribution is the box's outer size. It honours the box's own `width`, `min-width`,
  `max-width` and `box-sizing`; auto margins count as zero; cyclic percentages follow CSS Sizing 3 §5.2.1.
  A caller whose own rule needs the content's sizes asks for them; it does not take a contribution apart (§5.1).
- **C — Axis.** A contribution is on the inline axis of the container that asks. A child in an orthogonal
  flow gives its block extent.
- **D — Breaking.** Min-content takes every soft wrap opportunity layout would take; max-content takes none
  but forced breaks.
- **E — Fit.** Shrink-to-fit is min(max(min-content, available), max-content), computed by one function for
  every caller that fits.
- **F — Cost.** The measure does not run layout, except for the block extent of an orthogonal child, and
  there only where main's measure does (§7.2). One measure of a box measures each box under it once (§9).

| Pair | Required intersection |
|---|---|
| A × B | A box that layout sizes from a property (an image with `width: 20px`) contributes that size, not its content or natural size. A box layout does not place contributes nothing, whatever its properties. |
| A × C | The child list is the flat tree with `contents` elements replaced by their children, read the same way on both axes. An orthogonal child is still one box of the list. |
| A × D | The measure reads the item list layout packs (`collect_inline_items`), so a break opportunity exists in the measure exactly where an item boundary exists in layout. An atomic is one item in both. A run ends at a block-level child in both; sizes add inside a run, and between runs and blocks the largest wins (§7.1(d)). |
| A × E | The box whose width is fitted is the box that is then laid out. Fixup that changes the child list (CSS Tables 3 §2.2.1) runs before the measure, or the first layout and the second differ (`#11-intrinsic-measured-before-table-fixup`). |
| A × F | Counting the same boxes must not need a layout of them. Where the list depends on layout state (fixup, blockified styles), that state is settled before measuring, not by measuring. |
| B × C | Sizing properties are physical (`width`, `height`). The rule picks the pair on the asking axis; for an orthogonal child the block extent comes from a layout at the inline size layout will give it (§8, PR 4). |
| B × D | A box's min-content contribution is floored by its own minimum size and capped by its maximum size in that axis; breaking inside it cannot go below the floor. |
| B × E | The fit of an auto-width box uses the content sizes (§5.1), then the box's min and max sizes clamp the result. Edges are added once, by the box rule, not again by the caller. |
| C × D | Break opportunities are taken along the inline axis of the inline formatting context that holds the text, also when that context is vertical. |
| C × E | The available size in a fit is on the fitted box's own inline axis. In a vertical box this is the available height. |
| D × E | When the available size is below min-content the fitted box overflows its container rather than breaking further. Only a measure with a min-content gives this floor. |
| B × F | The box rule reads styles and natural sizes only. It never lays out to learn a size a property already states. |
| C × F | The orthogonal case is the one place the measure calls layout: one probe per orthogonal child, with `is_probe` set. A probe measures again inside, so the atomic term adds no way into one (§7.2), and nothing a probe writes may outlive the final layout. |
| D × F | Text is measured once per item for max-content and once per unbreakable segment for min-content; both come from one pass over the item list. |
| E × F | A fit asks for the two contributions of one box once. It does not ask per available width. |

## §3. Spec coverage map

Section numbers and titles are from `.claude/tools/webref heading` and `coverage-map`; quoted prose is from
`.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS SIZING 3 §2.1 Auto Box Sizes | min-content, max-content and fit-content inline size | definite available size; min-content constraint; otherwise | `shrink_to_fit_width` (intrinsic/mod.rs), `fit_inline_content` | ✓ | yes |
| CSS SIZING 3 §2.2 Intrinsic Size Contributions | outer size; auto margins zero; max floored by min | all | box rule in `compute_intrinsic_sizes`; `with_inline_margins` | ✓ | yes |
| CSS SIZING 3 §5.1 Intrinsic Sizes | sizes of a float in a zero or infinite containing block; opposite-axis limits through the ratio; replaced boxes without natural size | natural size present (PR 0's solver, read by PR 1); absent (not taken, §10.2 D12) | `explicit_intrinsic` | ✗ | yes |
| CSS SIZING 3 §5.2 Intrinsic Contributions | contribution of a box | all | `intrinsic_on_parent_axis` | ✓ | yes |
| CSS SIZING 3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes | rules 1 to 4, with rule 3's floor from the other axis through the ratio; a percentage on the other axis is not cyclic and resolves against a definite containing block (§10.1 D33) | replaced / non-replaced × min / max × preferred, max, min size, margin, padding; other-axis reference definite or not | box rule and the solver's reference (PR 1) | ✓ | yes |
| CSS SIZING 3 §5.2.2 Compressible Replaced Elements | which form controls count as replaced for rule 3 | `input` of a type that is not button-like, `select`, `textarea`, `progress`, `meter`; not `button`, not `output`. `marquee` has no control state and is not taken | the predicate of §7.1(a) (PR 1); IBP-classify's answer when it lands | ✗ | yes |
| CSS SIZING 3 §3.3 Box Edges for Sizing: the box-sizing property | which box a stated size measures | `content-box`; `border-box`, for the preferred, minimum and maximum size, replaced or not | `OwnSizing` (PR 1); `AxisSizing`'s `constrained` and the solver (PR 0) | ✓ | yes |
| CSS2 §10.3.5 Floating, non-replaced elements | shrink-to-fit width; "CSS 2 does not define the exact algorithm" for the two preferred widths | auto width; floats side by side in the measured box (PR 3, §8) | `layout_float` (PR 3) | ✗ | yes |
| CSS2 §10.3.7 Absolutely positioned, non-replaced elements | cases 1 and 3, shrink-to-fit | auto width with one or both insets auto | `layout_absolutely_positioned` (PR 3) | ✗ | yes |
| CSS2 §10.3.9 inline-block, non-replaced elements in normal flow | shrink-to-fit as for floats | auto width | `shrink_to_fit_input` | ✓ | yes |
| CSS2 §10.3.3 Block-level, non-replaced elements in normal flow | both margins auto: centre | table with a used width (PR 2) | `apply_margin_auto_centering` | ✗ | yes |
| CSS2 §10.4 Minimum and maximum widths: min-width and max-width | clamp; the table for a box with a ratio and both sizes auto | row 5, vertical grid (G2 of docs/plans/2026-12-grid-block-size.md); row R, replaced boxes (PR 0) | `layout_grid`; the solver in block/replaced.rs | ✗ | yes |
| CSS2 §10.3.2 Inline, replaced elements | used width from the natural size, or from the used height through the ratio | row R (PR 0); the same for height, §10.6.2 | the solver in block/replaced.rs | ✗ | yes |
| CSS TEXT 3 §5.5 Line Breaking Details | opportunity before and after an atomic inline; none at inline box boundaries or out-of-flow boxes; forced breaks | atomic; placeholder; forced line; the GL / WJ / ZWJ exception and no-wrap (not in layout, §7.3) | `inline/measure.rs` (PR 1) | ✗ | yes |
| CSS TEXT 3 §4.1.1 Phase I: Collapsing and Transformation | collapse across items; a space after an atomic is kept | all | `collapse_inline_whitespace` (read, unchanged) | ✓ | yes |
| CSS TEXT 3 §4.1.2 Phase II: Trimming and Positioning | trailing space at a line end | not taken: the line-box memo's min-content prerequisite PR owns it (§6.3) | — | ✗ | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | `none` generates no box; `contents` is replaced by its contents | both | `participating_children`, `collect_inline_items` | ✓ | yes |
| CSS DISPLAY 3 §A Glossary | *atomic inline*: an inline-level box that is replaced, or that establishes a new formatting context | both; the replaced branch entered the item list with II-1 (#1157), through `inline_child` (§6.3) | `collect_inline_items_inner` (read by PR 1, not changed) | ✓ | yes |
| CSS WRITING MODES 4 §7.3 Orthogonal Flows | block extent of an orthogonal child | same or orthogonal; an orthogonal atomic is PR 4's (§7.2, §8) | `intrinsic_on_parent_axis` | ✗ | yes |
| CSS WRITING MODES 4 §7.3.1 Available Space in Orthogonal Flows | the inline size an orthogonal child is laid out at | PR 4 (§8) | `intrinsic_on_parent_axis` | ✗ | yes |
| CSS DISPLAY 3 §1 Introduction | a text sequence is a contiguous sequence of sibling text nodes | the text-item PR (§6.4) | the grouping rule | ✗ | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | white space between table parts generates no box; fixup before sizes | row 6; BF-2 | `compute_table_intrinsic`; fixup entry (BF-2) | ✗ | yes |
| CSS TABLES 3 §3.1 Core layout principles | a table does not fill its containing block; auto margins centre it | PR 2 | `layout_table` | ✗ | yes |
| CSS TABLES 3 §3.8.2 Computing Cell Measures | cell intrinsic offsets; total horizontal border spacing | separated; collapsed | column measure (PR 2) | ✓ | yes |
| CSS TABLES 3 §3.8.3 Computing Column Measures | span 1, then span N; `col` and `colgroup` widths; fixed mode | all | column measure (PR 2) | ✓ | yes |
| CSS TABLES 3 §3.9.1 Computing the table width | CAPMIN, GRIDMIN, GRIDMAX, used min-width, used width | `width: auto`; other | `layout_table` (PR 2) | ✓ | yes |
| CSS TABLES 3 §3.9.3 Distribution algorithm | columns share the assignable width by their measures | rewritten on the PR 2 measure (§8) | `auto_column_widths` (PR 2) | ✗ | yes |
| CSS TABLES 3 §3.9.3.2 Distributing excess width to columns | the excess goes to columns by their measures, not in equal parts | PR 2 (§8) | `auto_column_widths` (PR 2) | ✗ | yes |
| CSS FLEXBOX 1 §4 Flex Items | a child text sequence is an anonymous flex item; white space only is not rendered | row F1 (the text-item PR, §6.4) | `collect_flex_items` | ✗ | yes |
| CSS FLEXBOX 1 §4.5 Automatic Minimum Size of Flex Items | content, specified and transferred size suggestions; non-scrollable overflow | PR 5 (§8) | `compute_automatic_minimum` | ✗ | yes |
| CSS FLEXBOX 1 §9.2 Line Length Determination | flex base size of an item whose basis is `content` or auto | PR 5 (§8) | `collect_flex_items` | ✗ | yes |
| CSS FLEXBOX 1 §9.9.2 Flex Container Intrinsic Cross Sizes | inline size of a column container | single-line; multi-line (PR 5, §8) | `compute_flex_intrinsic` | ✗ | yes |
| CSS OVERFLOW 3 §3.1 Managing Overflow: the overflow-x, overflow-y, and overflow properties | `clip` is not a scrollable value | PR 5 (§8) | `compute_automatic_minimum` | ✗ | yes |
| CSS FLEXBOX 1 §9.9.1 Flex Container Intrinsic Main Sizes | container sizes from item contributions | §9.9.1.1 taken; §9.9.1.2 not taken (§10.1 D8); §9.9.1.3 for multi-line min-content | `compute_flex_intrinsic` (PR 5) | ✗ | yes |
| CSS FLEXBOX 1 §9.9.3 Flex Item Intrinsic Size Contributions | item contribution | PR 5 | `collect_child_intrinsic_sizes` | ✗ | yes |
| CSS GRID 2 §6 Grid Items | a child text sequence is an anonymous grid item | row 8 (the text-item PR) | `collect_grid_items` | ✗ | yes |
| CSS GRID 2 §7.1 The Explicit Grid | tracks from `grid-template-areas` count | row 1 (PR 4) | `compute_grid_intrinsic`, `layout_grid` | ✗ | yes |
| CSS GRID 2 §12.5 Resolve Intrinsic Track Sizes | minimum, min-content and max-content contributions size tracks | PR 4 (§8) | `measure_item_content`, `build_contributions`, `resolve_intrinsic_sizes` | ✗ | yes |
| CSS GRID 2 §6.6 Automatic Minimum Size of Grid Items | which items have a content-based minimum | PR 4 (§8) | `measure_item_content` | ✗ | yes |
| CSS GRID 2 §12.1 Grid Sizing Algorithm | columns, then rows from the items at those columns, then columns again | PR 4 (§8) | `layout_grid` | ✗ | yes |
| CSS GRID 2 §12.7 Expand Flexible Tracks | used flex fraction with indefinite free space | row 2 (PR 4) | `compute_grid_intrinsic` | ✗ | yes |
| CSS GAPS 1 §2.1 Row and Column Gutters: the row-gap and column-gap properties | which gap lies on which axis | row 7 (PR 5) | `layout_flex` | ✗ | yes |

The breadth is that of the whole program. PR 1 touches the seven CSS Sizing 3 rows, the two CSS Text 3
§5.5 and §4.1.1 rows and CSS Display 3 §2.5; PR 0 the CSS2 §10.4 and §10.3.2 rows and CSS Sizing 3 §3.3.
The CSS Display 3 §A row was the inline-images work's (II-1). The entry PR touches no row. The preflight's
split verdict is met by the split into eight units (§1). PR 1 alone is ten rows over three
specifications; its two parts (the box rule and the inline term) stay in one PR for the reason of
§10.1 D2.

## §4. All rows

"Row" numbers are the slot's (the Where table of `#11-intrinsic-contribution-producer`, PM 1156). Rows T,
F1, B and R are not in that table: T is `#11-auto-width-table-fills-container`; F1 and B were found by reading
for this memo, R by the plan review of 68d964b4. The PR column uses the unit names of §1. Paths are under crates/layout/. Measured values are from
handoff/codex-lanes/l1/classify-3fb1140d.md (head 3fb1140d, or bcd12247 for row 11) unless another source is named.

| Row | Defect | Caller | Today | Right value and rule | PR |
|---|---|---|---|---|---|
| 10 | An atomic inline counts as zero in both contributions | `compute_block_intrinsic` → `min_content_inline_size`, `max_content_inline_size` (elidex-layout-block/src/inline/measure.rs) | A grid item whose only child is a 40px `inline-block`: used width 0 (measured) | 40. CSS Sizing 3 §2.2: contributions are "based on the outer size of the box" | 1 |
| B | The box rule ignores the box's own properties: `min-width` / `max-width` of a non-replaced box are never applied, no percentage is treated as cyclic, and a replaced box's percentage reference is always indefinite | `explicit_intrinsic` (elidex-layout-block/src/intrinsic/mod.rs) | A box with `min-width: 100px` contributes its content (read). Before PR 0 a 60px-wide image with `width: 20px` contributed 60; since PR 0 `explicit_intrinsic` asks the solver with the box's own sizes and contributes 20 (read at dabc0feb6) | 100; 20. CSS2 §10.3.2 by way of PR 0's solver `used_replaced_size`; CSS Sizing 3 §5.2.1 note: "also floored by the minimum size in its own axis" | 1 |
| R | Layout sized the two axes of a replaced box apart, and read its minimum and maximum without `box-sizing` (fixed by PR 0) | `layout_block_inner` → `used_replaced_size` (block/replaced.rs); before PR 0, `resolve_replaced_width`, `resolve_replaced_height` and `AxisSizing`'s `constrained` with its `replaced` parameter | A 60×30 image with `max-height: 15px` was placed 60×15 before PR 0 (derived); on main it is 30×15 (read: the solver's §10.4 table) | 30×15. CSS2 §10.4, the table for a ratio with both sizes auto (§6.5) | 0 (landed) |
| 6 | White space in a row counts as a column | `compute_table_intrinsic` (elidex-layout-block/src/intrinsic/table.rs) | 30px cell, spacing 8: 30/30 without leading white space, 38/38 with (measured) | The same value both ways (46 once row 11 is fixed; derived). CSS Tables 3 §2.2.1. The unlanded branch `layout-table-track-boxes` already filters these children here (read at 704a6e676) | 2 |
| 11 | The two outer spacing edges are missing | `compute_table_intrinsic` | 60px cell, spacing 10: 60/60 (measured, bcd12247) | 80/80. CSS Tables 3 §3.8.2: spacing "times one plus the number of columns" | 2 |
| T | An auto-width table fills its containing block; columns share space without regard to content; `margin: auto` does not centre it | `layout_table` → `resolve_content_width`, `compute_column_widths` (elidex-layout-table/src/helpers.rs) | Columns "one"/"three" and "two"/"four": 501 and 501 (measured at cf5475122, handoff/layout/auto-width-table-scope.md) | max(min(GRIDMAX, containing block width), used min-width), CSS Tables 3 §3.9.1; centring, §3.1 and CSS2 §10.3.3 | 2 |
| T2 | `compute_table_intrinsic` is a second column measure: no `rowspan`, no `col` widths, no captions, a spanning cell split equally | `compute_table_intrinsic` | (read) | One measure, CSS Tables 3 §3.8.3 | 2 |
| 9 | Floats and absolutely positioned boxes use a second walk with no min-content; it reads physical `width` in every writing mode and knows nothing of flex, grid or table content | `layout_float`; `layout_absolutely_positioned` → `shrink_to_fit_width` (elidex-layout-block/src/positioned/constraints.rs) → `max_content_width` | An empty grid with tracks, floated or absolutely positioned: 0×43 (measured). Fit is min(preferred, available) (read) | 57×43; min(max(min-content, available), max-content), CSS2 §10.3.5 and §10.3.7 | 3 |
| 8 | Direct text in a grid container is not an item | `collect_grid_items` (elidex-layout-grid/src/helpers.rs) | "Hello": 0/0; the block control gives 35.546875 (measured). In a 300×100 grid centred both ways the text is painted at x 0, baseline 14.3 (measured at a5b82ee75) | An anonymous grid item of the text's size, placed as an item. CSS Grid 2 §6 (§6.4) | text-item |
| 1 | Tracks named only by `grid-template-areas` are not counted | `compute_grid_intrinsic` (elidex-layout-grid/src/helpers.rs), `layout_grid` (elidex-layout-grid/src/lib.rs) | Nested empty grid with two areas: 0×0 (measured) | 57×43. CSS Grid 2 §7.1 | 4 |
| 2 | An empty `fr` track is unbounded as soon as another track holds an item. So is a flexible track with items: its growth limit stays infinite, and an `inline-grid` with the column `1fr` and a 50px item fills the 300px that are available (docs/plans/2026-12-grid-block-size.md §5, C-inline-grid-1fr) | `compute_grid_intrinsic` | 30px + 7px gap + empty 1fr: width 100, contributions 37/∞ (measured) | 37, 37/37. CSS Grid 2 §12.7, indefinite free space | the max-content half landed on its own before `#11-min-size-initial-value-auto`: a second call of `resolve_tracks` with an indefinite space; the min-content half: 4 |
| 5 | A vertical grid's used width escapes `min-width` / `max-width` | `layout_grid` | 43×57, 43×57, 90×57 (measured) | 80×57, 25×57, 25×57. CSS2 §10.4. Not a measure defect; it is in the slot and in the same function | G2 of docs/plans/2026-12-grid-block-size.md |
| G | Grid track sizing measures items by two layouts, at 1px and at the container width | `measure_item_content` (elidex-layout-grid/src/helpers.rs) | An auto-width block item reports the probe width as its max-content (read). With `grid-auto-flow: column; justify-content: start` each auto column is 1024px in a 1024px viewport (measured at a5b82ee75) | The item's minimum, min-content and max-content contributions, from the content sizes and `OwnSizing`. CSS Grid 2 §12.5, §6.6 (§8) | 4 |
| 7 | Not a defect (corrected 2026-12-27; the row said that a vertical flex container exchanges its two gaps) | `layout_flex` (elidex-layout-flex/src/lib.rs) | Two 20px items of a `row` container in a vertical writing mode: 19, the `column-gap`, between them (measured) | The same. CSS Gaps 1 §2.1: the `column-gap` lies between the items of a line in a `row` container, in every writing mode | 5 pins it |
| F1 | Direct text in a flex container is no item: layout gives it no size and no place, the painter draws it at the container's content start, and the measure counts it | `collect_flex_items` (elidex-layout-flex/src/helpers.rs) skips a child without a style; `collect_child_intrinsic_sizes` counts it; `emit_inline_run` (crates/core/elidex-render/src/builder/inline.rs) paints it by its fallback | In a 300×100 `flex` centred both ways the text is at x 0, baseline 14.3. An `inline-flex` link with 4px padding that holds only text is 36.2 wide and 8 high, the padding only (measured at a5b82ee75, handoff/layout/direct-text-items.md) | An anonymous flex item, CSS Flexbox 1 §4 (§6.4) | text-item |
| F | Flex measures items by layout: base size at 1e6 or the container width, automatic minimum at 1px | `collect_flex_items`, `compute_automatic_minimum` | Two auto-width links in a row with `gap: 20px`: 502px each in a 1024px viewport (measured at a5b82ee75) | Each link at its text's width. Base size, automatic minimum and contribution each from the content sizes and `OwnSizing`. CSS Flexbox 1 §9.2, §4.5, §9.9.3 (§8) | 5 |
| 3, 4 | Content heights of a vertical grid differed from the expected values on both commits compared | `layout_grid` | Finding 4's height became 57 at the fix (handoff/codex-lanes/l1/pr-ga-pm1156-sites.md). The state on main is not measured | Re-measure before PR 4's plan (§10.2 D9) | 4 |

Four further defects that the rows meet. The program did not own them at the planning base; the first is
now closed, and the measure half of the last is PR 1's (§10.1 D33):

- **A replaced element with `display: inline` got no inline layout** (closed by II-1 for elements with
  their replaced content). At the planning base `is_atomic_inline` (elidex-layout-block/src/inline/collect.rs)
  tested four display values only, so an `<img>` or an `<iframe>`, which compute to `inline`, got no item.
  Since II-1 (#1157) `inline_child` also makes `InlineChild::Atomic` of a `display: inline` element that
  `is_atomic_inline_element` names: a replaced element (an image with `ImageData`, a drawn canvas, an
  `<iframe>`) or a widget, which includes a default `<meter>` and `<progress>` (read). Only `input`,
  `textarea`, `select` and `button` are `inline-block` by UA rule. `#11-replaced-inline-no-atomic-layout`
  is closed for elements with content; an undrawn `<canvas>` and `<video>` stay with IBP (§6.3).
- **`white-space: nowrap` in line breaking.** Layout and the measure read it through the same two
  functions (`allows_soft_wraps`, `InlineItem::can_start_line`). Between two items the collection settles
  once whose `white-space` decides (`settle_line_starts`): that of the box around a space that disappears
  at the break, else that of the nearest common ancestor (CSS Text 3 §5.5); at an atomic after such a
  space either is enough. Before the last
  piece of an item the packer also asks for the room of what joins it (`joined_widths`). This closed
  `#11-white-space-nowrap-ignored-by-line-breaking` (§7.3, §10.1 D6).
- **A multi-column container is measured as a block container.** Layout sends a box with `column-count` or
  `column-width` to `layout_multicol` (the `is_multicol` arm of `dispatch_inner`); the measure's `match` in
  `content_sizes_of` has no such arm and takes the block measure (read). Whether the value is wrong
  was not checked against a specification for this memo. The entry PR makes the difference visible and
  keeps it (§5.2). Slot `#11-multicol-intrinsic-size-as-block` (owner: Layout, 2027-02-28; §10.1 D15).
- **The measure gives a replaced box no percentage reference.** Layout resolves a percentage `height`
  on a replaced box against a definite containing-block height since #1131 (0e53d38cb; `used_height` in
  `used_replaced_size` reads `reference.height`), so an image of natural size 60×30 with `height: 50%` in
  a block of `height: 40px` is placed 40 wide (read). `explicit_intrinsic` still calls the solver with
  both references indefinite and measures it 60 (read). This is what is left of
  `#11-replaced-percentage-height-ignored` (Layout, 2027-01-31): its layout half landed in #1131, and PR 1
  closes the measure half by passing the reference (§7.1(a), §10.1 D25, D33).

## §5. The one measure

### §5.1 Parts

1. **Two questions about a box.** Callers do not all need the same number. A table cell, a grid item and
   a flex item each need the content's sizes apart from the box's own `width`; a block child or an atomic
   inline needs only the contribution. So the entry answers two questions, both on the inline axis of the
   container that asks (invariant C):

   | Question | Returns | Has applied |
   |---|---|---|
   | **Content sizes** | The min-content and max-content sizes of the content box (CSS Sizing 3 §5.1): the box as if its preferred size on that axis were auto, with no minimum or maximum. For a box with children, the content measure of its formatting context (part 3). For a replaced box, what PR 0's solver gives on that axis, with the other axis's stated size and limits kept and resolved against the other axis's reference when it is definite (§7.1(a), §10.1 D33) | Nothing of the box's own on that axis. No padding, border or margin |
   | **Contribution** | The outer min-content and max-content contributions (CSS Sizing 3 §5.2) | The box rule (part 2): preferred, minimum and maximum size, `box-sizing`, cyclic percentages, then padding, border and margins |

   Both are built from one record that is read from the style and walks nothing:

   ```rust
   /// A box's own sizing on one axis, as a contribution reads it. Every length is a content-box
   /// length: `box-sizing` is applied here, for every box, and nowhere else in the measure.
   pub struct OwnSizing {
       pub preferred: Stated,            // Auto | Length(f32) | Cyclic
       pub min: f32,                     // a percentage is zero (§5.2.1 rule 4)
       pub max: Stated,                  // Auto means none
       pub replaced: bool,               // `replaced_size` answers for the box (§7.1(a))
       pub compressible: bool,           // §5.2.1 rule 3 applies to it; not implied by `replaced`
       pub transferred_min: Option<f32>, // the other axis's minimum, through the ratio (rule 3 only)
       pub edges: f32,                   // padding + border, percentages as zero
       pub margins: f32,                 // auto and percentage margins as zero
   }

   impl OwnSizing {
       /// The box rule: content sizes in, outer contribution out. `content` runs only when the
       /// result depends on it (not when the preferred size is a length).
       pub fn contribution(&self, content: impl FnOnce() -> IntrinsicSizes) -> IntrinsicSizes;
   }
   ```

   Field names are PR 1's to settle. Three properties are fixed here:

   - **One walk per question asked.** A caller that needs both the content sizes and the contribution asks
     for the content sizes once and gets the contribution from `OwnSizing::contribution` (NEW), which is
     arithmetic. No caller measures a box twice, and none lays it out to learn either.
   - **Callers read no sizing property of the box.** `width`, `min-width`, `max-width`, `box-sizing` and
     their percentages reach a caller only through `OwnSizing`. A caller whose specification combines them
     its own way does so from the record:

     | Caller | Asks | Combines by |
     |---|---|---|
     | Block child, atomic inline, float, positioned box | contribution | nothing of its own |
     | Fit of an auto-width box (`fit_inline_content`) | content sizes | invariant E, then the box's minimum and maximum |
     | Table cell (PR 2) | content sizes and `OwnSizing` | CSS Tables 3 §3.8.2 |
     | Grid item (PR 4) | content sizes and `OwnSizing` | CSS Grid 2 §12.5 (minimum contribution), §6.6 |
     | Flex item (PR 5) | content sizes and `OwnSizing` | CSS Flexbox 1 §9.2 (base size), §4.5, §9.9.3 |

   - **Content is never got by subtraction.** `inner_intrinsic_sizes`, which takes padding and border off
     a border-box size, is deleted in PR 1 (§7.1(b)). It returns the stated width for a box that has one.

   A third question, "the block extent of this box at a given inline size", exists today only as the
   probe inside `intrinsic_on_parent_axis`. Grid rows and orthogonal children both need it. PR 4's plan
   settles its shape (§8); PR 1 leaves the probe as it finds it and adds no way into it (§7.2).
2. **Box rule** (invariant B): `OwnSizing::contribution` (NEW). Preferred size if the property states one;
   otherwise the content sizes; then the maximum and the minimum; then padding, border and margins
   (§7.1(a)). It is the only place the measure applies a box's own properties.
3. **Content measure**, one per formatting context, chosen by the one classification of §5.2: block (runs
   and blocks, §7.1(d)), inline (the item list of one run), flex, grid, table.
4. **Fit.** `shrink_to_fit_width` in elidex-layout-block/src/intrinsic/mod.rs is the only shrink-to-fit
   function. `fit_inline_content` applies it with the box's edges and limits.

### §5.2 One classification and one value handed down (the entry PR; §10.1 D1)

The entry PR's own plan is docs/plans/2026-12-intrinsic-entry-pr.md; this section is corrected by it.

Before the entry PR (read):

- Layout chooses in `dispatch_inner` (crates/layout/elidex-layout/src/layout/mod.rs), a `match` on
  `style.display`: `contents` (no box), flex, grid, table, then a guard arm for a multi-column container
  (`is_multicol`), then block for everything else.
- The measure chooses in `content_sizes_of` (elidex-layout-block/src/intrinsic/mod.rs; in
  `compute_intrinsic_sizes` before PR 1), a second `match` on `style.display`, after the replaced branch:
  flex, grid, table, then block for everything else.
- The fixup walk that BF-2 added (`dispatch_children`, elidex-layout/src/layout/fixup_walk.rs) repeats
  layout's choice in a third `match`.
- Layout and the measure differ for a multi-column container, for `contents`, and for a replaced box whose
  `display` is flex, grid, table or, with columns, a block value; nothing makes them agree.
- elidex-layout-block cannot call the grid or table crates. Grid comes in as a function pointer
  (`GridIntrinsicFn`) that every function of the measure passes along, and the table and flex measures were
  written inside elidex-layout-block, apart from their layout code. PR 2 needs the table crate's cell grid
  (spans, `col` elements, collapsed borders) for the column measure, and PR 3 needs to reach the grid measure
  from `layout_float`, which has no such pointer.

The entry PR changes four things and no value:

1. **One classification.** One function in the orchestrator crate (crates/layout/elidex-layout) takes a
   box's computed style and says which formatting context the box makes. It (`formatting_context`) returns an enum (`FormattingContext`) with one variant
   per kind: none (`contents`), block, multi-column, flex, grid, table. `dispatch_inner`, the measure and the
   fixup walk all `match` on that enum, with every variant written out and no wildcard arm, so a new kind does
   not compile until each of the three has an arm for it. No other code chooses a formatting context from
   `display`. Other questions asked of `display` are not this one and stay where they are: whether a box is
   inline-level and atomic (`is_atomic_inline`), and whether a container wraps misparented table parts
   (`wraps_misparented_parts`).
   Two of the three differences become two arms of the measure that say so: the multi-column arm and the
   `contents` arm both call the block measure, as today. The entry PR does not correct them; the multi-column arm names slot
   `#11-multicol-intrinsic-size-as-block` (§10.1 D15). The third, the replaced box, stays at the replaced
   branch of `content_sizes_of`, which names its receivers: `#11-replaced-element-with-table-display`, and
   `#11-button-layout` for a `<button>` (the entry PR's plan §4.2).
2. **One value handed down.** Today `ChildLayoutFn` (elidex-layout-block/src/lib.rs) travels two ways: as
   a parameter of every layout function and as the field `layout_child` of `LayoutEnv`. The entry PR replaces
   the type by one `Copy` value (`FormattingDispatch`) that holds both entries, built in one place in the orchestrator
   (`DISPATCH`):
   - the layout of a child, today's `dispatch_layout_child`:
     `fn(&mut EcsDom, Entity, &LayoutInput<'_>) -> LayoutOutcome`;
   - the content sizes of a box (`content_sizes_by_context`, crates/layout/elidex-layout/src/intrinsic/mod.rs):
     `fn(&mut EcsDom, &ContentQuestion<'_>, &LayoutEnv<'_>) -> IntrinsicSizes`. One pointer serves both
     questions of §5.1 and the two border-box forms (PM 2772): since PR 1 all of them meet in
     `content_sizes_of`, which calls it under the depth check, the box rule and the replaced branch. Only that
     function can build a `ContentQuestion`. `own_sizing` reads the style only and is called directly.

   Everything that took `ChildLayoutFn` takes that value. The measure entry is never a second argument.
   `GridIntrinsicFn` and its parameter on every function of the measure go, also on `intrinsic_contribution`
   and `content_sizes` (§7.1(b)). So do the four places that pass `compute_grid_intrinsic` by name:
   `shrink_to_fit_input` and the wrapper `compute_intrinsic_sizes` in the orchestrator (the wrapper goes too),
   the item sizing in elidex-layout-grid/src/position.rs, and `compute_grid_intrinsic` itself.
   `layout_block_only`, which tests pass as `layout_child`, gets a matching value with a block-only measure
   (`BLOCK_ONLY`).
3. **Seats.** The orchestrator holds the classification, all three `match`es and the value. elidex-layout-block
   keeps the box rule and the block and inline measures; it calls the orchestrator's `match` under the box
   rule. The grid measure (`compute_grid_intrinsic`) is called from the `match` directly.
   The table and flex measures stay in elidex-layout-block for now and are called from the `match`; PR 5 and
   PR 2 move them to their crates. After PR 2 each formatting-context crate owns its layout and its content
   measure. This is static dispatch for built-ins, the same seat as layout's.
4. **The plugin trait.** `LayoutModel` in crates/core/elidex-plugin/src/traits.rs has a `layout` method and
   no measure, and no crate under crates/layout/ names it (read: `git grep -l LayoutModel -- crates` finds
   elidex-plugin only). So there is no plugin seat for the measure today. When layout moves onto that trait,
   the measure moves with it, as a method of the same trait, and the classification becomes the choice of
   the plugin. The receiver is slot `#11-layout-model-trait-has-no-measure` (owner Layout, 2027-02-28).

**No change of behaviour, and how a reader checks it.**

- The entry PR's plan carries a table with one line per `Display` value, each with and without
  `column-count` / `column-width`: the function layout reaches today, the function the measure reaches
  today, and the same two after the PR. The before and after columns are equal on every line.
- A new test checks the classification function against that table, value by value.
- No existing assertion changes. In test code the diff touches only the places that build `LayoutEnv` or
  pass `layout_child`, to build the new value. A reader checks this in the diff of the test files.
- After the PR `git grep -n GridIntrinsicFn -- crates` and `git grep -n ChildLayoutFn -- crates` find
  nothing, and `git grep -n 'match style.display' -- crates/layout` finds no `match` that chooses a
  formatting context outside the classification function. The plan gives the three outputs before and after.
- The count tests of §9 give the same numbers before and after.

PR 1 does not need this: it keeps the pointer.

### §5.3 What each unit deletes

In the order of §1.

| Unit | Deleted | Left after it |
|---|---|---|
| PR 0 (landed) | `resolve_replaced_width` and `resolve_replaced_height` as two functions (one solver returns both axes, §6.5); the `replaced` parameter of `AxisSizing`'s `constrained` | Nothing for layout's replaced sizing in normal flow. Since #1131 positioned layout calls the solver too (positioned/layout.rs), and `stack_block_children` resolves a block-level replaced child's two axes with it before dispatch (block/children/stack.rs) (read) |
| PR 1 | `min_content_inline_size` and `max_content_inline_size` (one function over collected items returns both, §7.1(c)); `explicit_intrinsic` (replaced by the box rule); `inner_intrinsic_sizes`; the pass in `compute_block_intrinsic` that hands every child to the inline measure after the child loop; the hand-written margin additions in `compute_block_intrinsic`, `collect_child_intrinsic_sizes` and `compute_grid_intrinsic`; the style write in `collect_grid_items` (moved to `layout_grid` until the writer-removal PR (PM 2755)); the inline derivation of `child_containing_block` in `layout_block_inner`, and the three other hand-built copies of the same "specified then constrained" composition: `resolved_height` in elidex-layout-flex's lib.rs, `definite_height` in elidex-layout-multicol's lib.rs (`limits` then `clamp_min_max`), and the float's width in `layout_float` (block/children/helpers.rs) (all moved into `AxisSizing::definite_content_size` (NEW), which layout and the measure call, §7.1(b); §10.1 D36) | `max_content_width` still walks for floats and absolutely positioned boxes, and passes "atomics count zero" to the inline measure, as today. The floor for an inline box's edges (§7.1(d)) stays until the line-box memo's PR-1b |
| Entry PR | `GridIntrinsicFn` and its parameter; `ChildLayoutFn` as a separate parameter and field; the `match` on `display` in `content_sizes_of` of elidex-layout-block, in `dispatch_inner` and in the fixup walk; the orchestrator's wrapper `compute_intrinsic_sizes` (§5.2) | The table and flex measures are still in elidex-layout-block |
| Text-item PR | The two places that skip a child without a style, in `collect_grid_items` and in `collect_flex_items`; the copy of the grouping rule in `collect_child_intrinsic_sizes`; the painter's own run collection and its fallback inside a flex or grid container (§6.4) | Element items are still probed |
| PR 5 | The probe layouts in `collect_flex_items` and `compute_automatic_minimum` where the main axis is the item's inline axis; `collect_child_intrinsic_sizes` (the flex measure reads flex layout's item list); `compute_flex_intrinsic` leaves elidex-layout-block for the flex crate. In a column the probe in `collect_flex_items` stays, as the item's one probe; the probe of `compute_automatic_minimum` goes too: the minimum comes from the same layout as the base size, or from a rule PR 5's plan states (umbrella §5.1 (c)); and the measuring call in `layout_items_cross` goes instead, except for an item whose inline size depends on its block size (docs/plans/2026-12-layout-reuse-within-pass.md §5.1) | Nothing for a row; one probe per item of a column |
| PR 4 | The two probe layouts in `measure_item_content` (the style save and restore around them went in the writer-removal PR) | Nothing for grid |
| PR 2 | `compute_table_intrinsic` and its file; the two probe layouts per cell in `compute_column_widths` | Nothing for tables |
| PR 3 | `max_content_width`; `shrink_to_fit_width` in positioned/constraints.rs (the second function of that name); the inline min(preferred, available) in `layout_float`; "a float is a block-level child" in the block measure | No second measure anywhere |

After the last unit a search for `LayoutInput::probe` under crates/layout/ finds only: the block-extent
question (§5.1; the orthogonal case in `intrinsic_on_parent_axis` and what PR 4 makes of it), layout passes
that need a box (flex cross size, grid item placement, positioned layout, table cell layout) and multicol
balancing. Each unit's plan lists the remaining call sites and says which of these each one is.

## §6. Units, order and edges

### §6.1 Units

| Unit | Deliverable | Why here | Waits for |
|---|---|---|---|
| PR 0 | One solver for both axes of a replaced box, for layout and the measure (row R, §6.5). Landed as #1077 (b62a5e9c1) | PR 1's box rule reads a replaced box's content sizes from it | nothing |
| PR 1 | Box rule and the two questions; atomic inlines count in the inline measure; the percentage reference of a replaced box in the measure (rows 10, B; §10.1 D33) | Every later unit calls it: a cell, an item or a float that holds an image or a button. Without it an item that holds only a button or an image would measure 0 once PR 5 stops probing | Nothing left: PR 0 (#1077), L1's first font PR (#1100, f794c9bd3), II-0 (#1071, 411d1642f), II-1 (#1157, dabc0feb6) and the line feed and `br` PR (#1073, bdd7481c2) are on main (facts 1 to 4 below) |
| Entry PR | The measure entry handed down beside the layout entry, over one classification (§5.2). No change of behaviour | PR 5, PR 2 and PR 3 reach the measure through it | PR 1; L1's positioning PR (#1062) and first font PR (#1100), both landed (same functions, §6.2; §10.1 D16) |
| PR 5 | Flex: items measured, not probed; one item list for layout and the measure (row F; row 7 is pinned) | The 502px links (§1). Flex is on more pages than auto-width tables or shrink-to-fit floats | PR 1; the entry PR; L1's positioning PR; BF-2 (below; §10.1 D22) |
| PR 4 | Grid: items measured, not probed; area tracks; empty `fr`; the block-extent question and orthogonal boxes below an atomic (rows 1, 2, G, 3/4; the vertical limits of row 5 are in G2 of docs/plans/2026-12-grid-block-size.md) | The 1024px columns (§1) | PR 1; the entry PR (by order, not by need: the grid crate reaches the measure today); L1's positioning PR; the writer-removal PR (PM 2755), in place of BX-2b (PM 2762); the measurement of §10.2 D9; BF-2 as for PR 5 |
| PR 2 | One column measure; CSS Tables 3 §3.9.1 and §3.9.3; centring (rows 6, 11, T, T2) | After flex and grid by what pages show | the entry PR; `layout-table-track-boxes`, then BF-2, then BF-3 (§10.1 D10); L1's positioning PR |
| PR 3 | Floats and absolutely positioned boxes fit with the one measure (row 9) | Last in the chain, but free to go earlier (§10.1 D17): it needs only the entry | the entry PR; L1's positioning PR, and the first of its follow-ups that touches the same function (§10.1 D13). Row 9's 57×43 for a grid whose tracks come from `grid-template-areas` also needs PR 4 (row 1) |
| Text-item PR | A run of direct text in a flex or grid container is an item (rows 8, F1; §6.4) | Its own slot and plan (§10.1 D14). It adds no box and waits for no box work | II-1; L1's first font PR. Not BX-2c |

**Rows taken ahead of their unit** (PM 4029, 4033, 4039, 4040). docs/plans/2026-12-flex-items-measured.md puts the measure right before PR 5 makes flex
items as wide as it says. Its PR 5-0a takes from PR 2 the rows 11 and T2 and, of row T, the column widths by content: the measures of §3.8.2 and §3.8.3, and the
distribution of §3.9.3, percentage columns included; of a cell's own percentage, where the cell spans one column. Its PR 5-0b takes from PR 3 floats side by side in a block. The used width of a table
(§3.9.1) and its centring have a PR of their own (`#11-auto-width-table-fills-container`). Left for PR 2: row 6; the steps of §3.8.3 for a cell that spans several columns, and its percentage; percentage columns in the measure, where they count as none; collapsed borders in the measure; and the minimum of a cell with a stated width, which is
main's until then. Where the text below says that rows 11 and T2 are "still wrong" for PR 5, this paragraph replaces it.

**What PR 5 and PR 4 get from their predecessors, and what they do without PR 2.** They run before the
table work, so for a table inside a flex or grid item:

- A table as an item, or inside one, contributes what the table arm of the measure gives on main:
  `compute_table_intrinsic`, with rows 6, 11 and T2 still wrong, and a stated `width` on the table returned
  as it is. On main the item is probed by `layout_table`, which fills the probe (row T), so its base size
  is the container's width. The measured value is the content-based one. That is no worse than main
  (derived, not measured); PR 5's and PR 4's plans each pin it with one test.
- At the planning base the measure ran before table fixup (`#11-intrinsic-measured-before-table-fixup`).
  A probe is a layout, so an item's probe saw the item's children after `ensure_table_wrappers`, and the
  measure of the same item, on the first layout, saw them before; for an item that holds a table part
  with no table round it (a lone `display: table-cell`) the first and the second layout could differ
  (derived). So BF-2 was put before PR 5 and PR 4 (§10.1 D22). BF-2 has landed (#1156, 7ab7fc96f): table
  fixup runs before layout, so no table is measured before its cells are in rows.

**Before PR 1.** What PR 1 needs from the earlier work, stated as facts about main. All four PRs are on
main at dabc0feb6; §7.8 still runs each fact before code.

1. From L1's first font PR (#1100, `#11-text-no-per-character-font-selection`): text is measured with
   `measure_on_axis(font_db, &params, text, axis)` (elidex-text), which replaced `measure_text`; the font
   is selected per grapheme in elidex-shaping (`selection.rs`) (read). inline/measure.rs is not organised
   as runs of (range, font), as this memo first expected: its text measure still takes
   `font_db: &FontDatabase`, which §7.1(c) allows. PR 1 is written on that code.
2. From II-1 (#1157): an inline-level replaced element that has its replaced content, or a widget, is one
   `InlineItem::Atomic` in the list `collect_inline_items` returns: `inline_child`
   (inline/collect.rs) gives `InlineChild::Atomic` for an `inline-*` display and for a `display: inline`
   element that `is_atomic_inline_element` names (read).
3. From II-0 (#1071): an inline-level box takes its own margin box on a line, with auto margins as zero.
   At the planning base a replaced box, or a box with a set width, was laid out with the margins of a
   block-level box, so its margin box was as wide as the container and the next item wrapped. The cases of
   §7.7 marked ≡ compare the measure with the laid-out line and cannot pass without it.
4. From the line feed and `br` PR (#1073): a preserved line feed and a `<br>` each reach the item list as
   a mandatory break inside a text item, and the max-content pass starts its sum again there (read:
   `trim_mandatory_break` in `max_content_inline_size`; §7.1(c)).

Inline images are three PRs (§10.1 D18): II-0 gave fact 3, II-1 gave fact 2, II-2 is baseline alignment.
PR 1 does not need baseline alignment, because orthogonal atomics are out of it (§7.2): for an atomic in
the container's own orientation, alignment moves the item on the block axis of the line and leaves its
inline size alone. PR 4, which takes orthogonal atomics, comes after II-2.

The order was II-1, L1's first font PR, PR 0, PR 1, the entry PR, then II-2 and PR 5 (§10.1 D21), with
the line feed and `br` PR and, if it is small, the nowrap fix (§10.1 D6) before PR 1. Everything before
PR 1 in it is on main except the nowrap fix: no commit since the planning base names it, and §7.8 checks
layout's wrapping (§7.3). BF-1 (landed as #1068,
b9cdd3ffb) edits elidex-layout-block/src/intrinsic/table.rs and the table fixup, and no function of
PR 1's (read from its branch diff before it landed). Table text (#1090, a289cad3c) edits the flush in
block/children/helpers.rs and inline reconcile and pack, not `max_content_width` (the earlier plan
review's reading).

### §6.2 Edges to L1's open work

Read from handoff/codex-lanes/l1/ssot.md (top block) and from the branches themselves.

| L1 work | What it touches (read from the branch, unless said) | Our units in the same functions | Order |
|---|---|---|---|
| First font PR (`#11-text-no-per-character-font-selection`), landed as #1100 (f794c9bd3) | inline/collect.rs, styled_run.rs, measure.rs, mod.rs and pack (from PM 2103) | PR 1: inline/measure.rs, and it reads the item list | Landed first; PR 1 starts from a main that has it (§6.1 fact 1, §7.1(c), §7.8) |
| Positioning, branch `l1-document-positioned-layout` (`#11-fixed-element-without-layout-box`), landed as #1062 (63bbaa48d). Functions read at b27f7932; at its head 083df4682 its diff is in block/children/stack.rs, block/mod.rs, positioned/layout.rs and mod.rs, the lib.rs of flex, grid, multicol and table, and layout/mod.rs | `layout_table` (four hunks), `dispatch_layout_child`, `dispatch_inner`, `layout_root`, `layout_block_inner`, `layout_positioned_children`, `layout_flex` and `layout_grid` in their lib.rs | PR 1: one call each in `stack_block_children` and `layout_block_inner` (§7.1). Entry PR: `dispatch_inner`, `dispatch_layout_child`, and the `layout_child` parameter of every layout function in that list. PR 2: `layout_table`. PR 3: positioned layout. PR 4: `layout_grid`. PR 5: `layout_flex` | L1's PR lands first; the entry PR and PR 2 to PR 5 start from a main that has it. PR 1 can land on either side |
| The positioning follow-ups, five slots (functions as the PM names them, §10.1 D13) | `#11-positioned-percentage-used-assignment`: how used sizes pass from `layout_absolutely_positioned` to `layout_block_inner`; `resolve_size_value`, `resolve_inline_axis`. `#11-positioned-static-position-propagation`: `stack_block_children`, `layout_block_inner`, `collect_abspos_static_positions`, `layout_positioned_children`. `#11-local-positioned-containing-blocks`: `owns_positioned_descendants`, `collect_positioned_descendants`, `collect_inner`, `layout_positioned_children`. The paged pair `#11-paged-positioned-fragment-membership` and `#11-per-page-positioned-area` | PR 3: positioned layout; the calculation of `shrink_to_fit_width` stays with PR 3. PR 1 and the inline-image PRs: `stack_block_children` (the shared classification, §7.1(d)) | PR 3 goes before the first of these that touches the same function, and its plan says which one it expects to meet |
| BX-0, branch `layout-rc-bx0-plan` at 350c393c | No file under crates/layout/. It adds a ratchet over readers of layout boxes and render constructs, with allowlists | None in the same functions. A unit of ours that adds a reader of `LayoutBox`, or a component that rendering writes (§9, point 4), must add its census row once BX-0 is in | PR 1 adds neither (§7.1(a)). Checked again in each later plan |
| BF-3 (`collect_col_info`), BF-4 (`collect_row_group_infos`), BF-5 (`is_cell_empty`), written by L1 | Table structure readers in elidex-layout-table | PR 2 reads `col` widths through `collect_col_info` | PR 2 after BF-3; no shared function with BF-4 and BF-5 |
| Screen layout publication (plan 2091) | `layout_root` and the publication of boxes | None | None |

The entry PR changes the signature of every function that takes `ChildLayoutFn`, in every layout crate. It
is small in logic and wide in lines, so it meets every open branch that edits those functions. It lands
after L1's positioning PR, L1's first font PR and PR 1, and before II-2 and PR 5; the lane tells the PM a
day ahead (§10.1 D16, D21).

### §6.3 Edges inside the Layout lane

- **The line-box memo's min-content prerequisite PR** (docs/plans/2026-08-line-box-decorated-inline-content.md,
  §8) owns the segmentation and the trimming of both inline passes: joining across items, UAX #14 breaks,
  trailing spaces. It edits the same file as PR 1. PR 1 lands first (§10.1 D3): it adds the atomic term only
  and keeps the segmentation it finds, so the prerequisite can replace the segmentation under it. Row 10 is
  the defect of `#11-inline-atomic-intrinsic-contribution`, and PR 1 closes that slot. The line-box memo
  states this order since the commit that recorded D18. That memo's PR-1b owns the edge term of both
  sizes for an inline box; until then PR 1 keeps one floor (§7.1(d)), and PR-1b deletes it.
- **Inline images** (`#11-replaced-inline-no-atomic-layout`; handoff/layout/inline-images.md): II-0 and
  II-1 landed before PR 1 (PM 2104) and changed which elements are atomic and how wide an atomic is on a
  line (§6.1, facts 2 and 3). PR 1 reads the item list and never asks which elements are atomic, so its
  code is the same with or without them; its tests are not (§7.7). The one place PR 1 sorts children
  itself, the floor and the three-way classification of §7.1(d), asks `inline_child` as the collector
  does. Elements that have no replaced content (a `<canvas>` never drawn, a `<video>`) stay with
  IBP-layout and are absent from the list and from the measure alike (read: `is_replaced` is false for a
  canvas without `ImageData`).
- **The nowrap fix** (`#11-white-space-nowrap-ignored-by-line-breaking`, closed) landed after PR 1 (§10.1 D6). Whichever PR makes layout stop wrapping under `nowrap` and `pre`
  makes the inline measure stop too, in the same PR (invariant A; §7.3).
- **BF-2** (`#11-intrinsic-measured-before-table-fixup`) moved fixup ahead of layout and has landed (#1156,
  7ab7fc96f). At the planning base `shrink_to_fit_input` measured before `ensure_table_wrappers` ran in
  `dispatch_inner`. PR 2 makes every auto-width table depend on the measure, so BF-2 was put before PR 2,
  and before PR 5 and PR 4 for a table part inside an item (§6.1, §10.1 D22); that order now holds.
- **The writer-removal PR** (PM 2755; docs/plans/2026-12-layout-reuse-within-pass.md §9.4), an early part of
  BX-2b, removes grid's blockify write and the style save and restore. PR 4 deletes the probes those protect. That PR
  first; PR 4 does not wait for the rest of BX-2b (PM 2762).
- **BX-2c** (docs/plans/2026-12-render-constructs-out-of-dom-tree.md) is not needed by this program: the
  text item has no box of its own (§6.4, §10.1 D7).
- **`layout-table-track-boxes`** (unlanded, ours) edits `compute_table_intrinsic`, `compute_column_widths`
  and `layout_table`. PR 2 starts from a main that has it.
- **P-A / P-B** (docs/plans/2026-11-page-source-cursor.md) consume these values for fragmentation. The cases
  of handoff/codex-lanes/l1/gate45-d35344c4.md, findings 5 to 10, are their cells; finding 10 is row 10's.

### §6.4 Direct text in a flex or grid container (the text-item PR)

Slot `#11-direct-text-in-flex-and-grid-not-an-item` (owner Layout, 2027-01-10; §10.1 D14). The design and
the numbers are in handoff/layout/direct-text-items.md; this section fixes what the other units build on.

**Today** the text is painted, in the wrong place, and gives its container no height (rows 8 and F1;
measured at a5b82ee75). A link of the form `<a inline-flex>Text</a>` can be clicked only on its padding, and
text between two element items is painted on top of the first.

`collect_flex_items` and `collect_grid_items` skip a child without a style, so layout places no text.
The painter still paints it: `emit_inline_run` (crates/core/elidex-render/src/builder/inline.rs) finds no
`InlineFlow` on the run's first node and falls back to the parent's style and the nearest `LayoutBox`,
which is the container's (read). The flex measure counts the text (`collect_child_intrinsic_sizes`), so a
shrink-to-fit flex container is already as wide as its text. No unit of this program may stop that.

**The item is a layout result, not a box.** A text item has no margin, border, padding or background, no
element for script to ask about, and no containing block to provide. Layout needs four things of it: its
size, its origin, its first baseline and its place in the item list. They live in `FlexItem` / `GridItem`
during layout. There is no DOM node, no entity and no stored `LayoutBox` for it, so BX-2c is not needed.
Its lines are the `InlineFlow` on the run's first text node, as for an anonymous block.

**One grouping rule**, in elidex-layout-block, read by all four: `collect_flex_items`,
`collect_grid_items`, the flex measure and the painter. The in-flow children of a flex or grid container
become items, each an element or a run of text nodes (CSS Flexbox 1 §4, CSS Grid 2 §6):

- A run is a contiguous sequence of sibling text nodes (CSS Display 3 §1). A comment does not end a run.
  An element with `display: none` between two text nodes does: they are two items (§10.1 D14).
- A run of only document white space is no item, and any `InlineFlow` on its nodes is removed.
- Any other element ends a run, also a positioned one. Today the painter skips a positioned child without
  ending its run, so `text, relative item, text` would be painted as one run.

**One function lays a text item out.** It takes the container, the run and a `LayoutInput` and returns a
`LayoutOutcome`, as `layout_child` does, through `layout_inline_context`. Both containers call it where
they call `layout_child` for an item, and read the item's baseline from the outcome. Its min-content and
max-content sizes are the inline measure over the run (§7.1(c)); it has no `OwnSizing` beyond the initial
values, and it never uses the probes PR 5 and PR 4 remove.

**The painter** paints each run of the rule by its own flow. Inside a flex or grid container there is no
fallback: without a flow nothing is painted, which also ends the danger of stale text.

**Where it goes.** After II-1 and L1's first font PR (both edit the lines it edits). This memo recommends
it before PR 5 and PR 4, for one reason: PR 5 and PR 4 then replace the probes of an item list that
already holds the text items, and each list is changed once for text and once for probes, by different
lines. If it came after PR 5, PR 5 would have to carry the flex measure's text branch as a second child
walk until then. It does not depend on PR 1; whichever of the two lands second rebases one call, the text
branch of `collect_child_intrinsic_sizes` (§7.1(d)).

**Left with the text alone.** With this PR and before PR 5, a centred or single-text container is right,
but text beside a link still starts after that link's too-wide box (row F).

### §6.5 PR 0: replaced box sizing

Row R of §4. PR 0 had one code gate and no plan review of its own (§10.1 D26). It needed neither II-1 nor
L1's first font PR, and it landed as #1077 (b62a5e9c1); PR 1 sits on it.

**Before PR 0** (read at the planning base; the functions of row R). Layout resolved the width and clamped
it, then the height and clamped it, so a limit on one axis never reached the other; and `constrained`
skipped the `box-sizing` adjustment of a replaced box's minimum and maximum, through its `replaced`
parameter.

**What main does** (read at dabc0feb6). One function, `used_replaced_size` in
elidex-layout-block/src/block/replaced.rs, solves both axes together. It takes the style, the natural size
(`NaturalSize`, with an optional ratio), the assigned sizes (`UsedAssignment`), the percentage references
(`Size<Option<f32>>`) and the edges, and returns the used content-box size of both axes. It follows CSS2
§10.3.2 and §10.6.2 for the sizes before limits and CSS2 §10.4 for the limits: for a box with a ratio and
both sizes auto, the table of §10.4 (`constrain_with_ratio`); otherwise each axis is clamped, and an auto
axis follows the used size of the other through the ratio. `box-sizing` reads the preferred, minimum and
maximum size alike (CSS Sizing 3 §3.3): `AxisSizing`'s `constrained(value, reference, pb)` and
`limits` adjust for `border-box` whenever it is set. The two `resolve_replaced_*` functions are
gone. Its callers are `layout_block_inner` (block/mod.rs), `stack_block_children` and positioned layout,
both since #1131, and `explicit_intrinsic` (§7.1(a)).

A ratio is a fact of the content, not of having a size. An image with both natural dimensions above zero
has one (the `ratio` of `NaturalSize`). An iframe's 300×150 are default dimensions (`IframeData`), and a form
control's size is what `form_intrinsic_size` gives; neither has a ratio, so a limit on one axis leaves the
other alone.

**Also in PR 0.** `explicit_intrinsic` asks the solver too, with the box's own sizes and limits and both
references indefinite; PR 1 turns that into the two questions of §5.1. A percentage limit of a definite
zero is zero, for every block box (`limits` of `AxisSizing`). An atomic inline box gets its container's
definite block size as a percentage reference (`layout_atomic_items`, `containing_block_size`). One case
stays worse on main until PR 1 (§10.1 D33): an image with `height: 100px; max-height: 100%` in an
`inline-block` of height 30 is placed 60 wide, while its own measure (`explicit_intrinsic`) gives 200,
since the measure passes no reference. Case 25's second fixture pins it.

**Tests.** The table is what PR 0 planned. Expected values are the plan review's, derived from CSS2 §10.4,
not run. The image has natural size 60×30. "Before PR 0" is derived from the functions of row R.

| Fixture | Expected content box | Before PR 0 |
|---|---|---|
| Image, `max-height: 15px` | 30×15 | 60×15 |
| Image, `min-height: 50px` | 100×50 | 60×50 |
| Image, `box-sizing: border-box; padding: 0 5px`, with `max-width: 30px`; with `min-width: 90px`; with both; with `max-width: 6px` | 20×10; 80×40; 80×40; 0×0 (border box 30, 90, 90, 10 wide) | 30×30; 90×30; 90×30; 6×30 (border box 40, 100, 100, 16 wide) |
| Image, `height: 40px; box-sizing: border-box; padding: 5px 0; max-height: 30px` | 40×20 | 60×30 |
| Image with the same side padding and `max-width: 30%`, in a block of width 100 | border box 30 wide | 40 |
| `<button style="box-sizing: border-box; padding: 0 5px; border: 0; min-width: 90px">x</button>` | border box 90 wide | 100 |
| Iframe with no size set, `max-height: 75px` | 300×75 (control: no ratio) | the same |
| Image, `width: 100px; height: 70px` | 100×70 (control) | the same |
| The assigned-size cases of `replaced_assignment_resolves_only_unestablished_axes` | sizes unchanged; its counts restated for one solver | as that test has them |

What landed (block/tests/height_replaced.rs, read): `a_limited_image_keeps_its_ratio` (every §10.4 row, as
a block child), `a_limit_on_the_set_axis_changes_the_other_axis`,
`border_box_limits_of_an_image_include_its_edges`, `a_default_size_is_not_a_ratio` (an iframe with
`width: 600px` in place of `max-height: 75px`), `a_percentage_limit_of_a_definite_zero_is_zero`,
`huge_sizes_of_an_image_stay_finite`, `percentage_limits_of_an_inline_image_use_the_container` (an
`inline-block`, both writing modes), and `replaced_assignment_resolves_only_unestablished_axes` with its
`SOLVE_COUNT`. Not landed: the `<button>` fixture, the `inline-block` placement of each fixture, and
`max-width: 30%`. §7.7 case 35 is now the first test of the `<button>` fixture. Since II-1 a `<button>` is
`ControlBox::Button`: it is sized from its natural size by the solver and lays out its child `x` inside
that box. The expected border box of 90 still holds (derived: `replaced_size` answers for it, and the
solver applies the border-box `min-width`).

**Not in PR 0.** A percentage `height` on a replaced box, in layout and in the measure (layout's half
landed in #1131; the measure's is PR 1's, §10.1 D25, D33). Replaced boxes without a natural size (§10.2
D12). The other callers of `adjust_min_max_for_border_box` (flex, multicol, table) adjust on their own and
were not changed by removing the parameter (the plan review's reading); a replaced box sized by one of
them is that caller's unit's. Positioned boxes were in that list at the planning base; since #1131 a
replaced positioned box goes through the solver (positioned/layout.rs). PR 0 did not fire the trigger of
`#11-button-layout`; its description names the corrected case (§10.1 D23).

## §7. PR 1 in detail

### §7.1 What changes

All in crates/layout/elidex-layout-block/src/, except call sites in the grid crate and the orchestrator,
and the tests, and one parameter of the solver in block/replaced.rs (§10.1 D35). PR 1 starts from a main
that has L1's first font PR, II-0, II-1, the line feed and `br` PR and PR 0, which dabc0feb6 has (§6.1);
§7.8 lists what is checked on that main before code.

PR 1 is cut to what PR 5 needs: the content sizes and the contribution of an item without a layout of
it, right also when the item holds an image, a form control or an `inline-block`. What is left out:

| Left out of PR 1 | Taken by | Until then |
|---|---|---|
| An orthogonal box that is, or is inside, an atomic inline which main's measure does not reach (§7.2) | PR 4 | It counts zero, as on main |
| Floats that stand side by side in the measured box (§8, PR 3) | PR 3 | Each float counts as a block-level child, as on main |
| The edges of an inline box (padding, border, margin of a `span`) in a run's sizes | PR-1b of the line-box memo, which owns the edge term of both sizes. It adds the edges and `text-indent` per line, so the two examples of the test `indent_current_inline_edge_floor_beside_blocks` become 40 and 0 (50 and 50 now, by the floor); no term for the indent stays when the floor goes (PM 4520) | Layout gives them no advance; the measure keeps main's value ((d)) |
| A table box whose stated width is below its content's minimum (CSS Tables 3 §3.9.1) | PR 2 | The stated width is the contribution, as on main |
| The flex, grid and table rules that combine content sizes with `OwnSizing` (§5.1, §8) | PR 5, PR 4, PR 2 | Probes, as on main |
| A percentage reference that a layout caller assigns and the box's style does not state (layout takes an assigned reference first, `reference_or_else`): a stretched flex or grid item, a table cell, an absolutely positioned box with both block-axis insets (positioned/layout.rs gives it the origin `SizeOrigin::Definite`, read). Also a flex or grid item's reference where the container's style states it, since those two callers pass `None` in PR 1 (§7.1(b); §10.1 D33) | PR 5, PR 4, PR 2, PR 3, whose callers pass the reference their layout has | Indefinite in the measure, as on main |
| `text-indent` | Outside the original PR 1 scope | CSS Text 3 §8.1 now contributes the length component once per selected forced line for max-content and per selected piece for min-content. Until Layout unifies break opportunities, two 10px ideographs (日本) with a 5px indent give 25px min-content instead of 15px. |

**(a) The box rule** — intrinsic/mod.rs. `explicit_intrinsic` is replaced by `OwnSizing` (§5.1) and its
`contribution`. `OwnSizing` is read from the style; the asked axis picks `width` or `height` and their
minimum and maximum:

- A length becomes a content-box length: under `box-sizing: border-box` it loses padding and border,
  floored at zero, for the preferred, the minimum and the maximum size (CSS Sizing 3 §3.3).
- A percentage on the asked axis is cyclic (§5.2.1). A minimum becomes zero (rule 4). A preferred or a
  maximum size becomes `Cyclic`. Percentage padding and margins are zero; auto margins are zero.
- A percentage on the other axis is not cyclic: §5.2.1 treats specially only "a percentage value that
  resolves against a size in the same axis as the intrinsic size contribution" (`webref body css-sizing-3
  cyclic-percentage-contribution`). It resolves against the other axis's percentage reference when that
  is definite, as layout resolves it, and only a replaced box's content sizes read it (below; §10.1 D33).
- `replaced`: `replaced_size` answers for the box. Since II-1 that is an image with `ImageData` (also a
  drawn canvas), an `<iframe>` (`IframeData`), a control the engine draws (`ControlBox::Drawn`: every
  `<input>`, a hidden one included with natural size zero, `<select>`, `<textarea>`), and a `<button>`
  (`ControlBox::Button`, which lays out its children inside the box). It does not answer for `<meter>`,
  `<progress>` or `<output>` (`ControlBox::Ordinary`) (read: `with_replaced_content` in helpers.rs). So
  the content sizes of a `<button>` are the solver's answer on its natural size (`form_intrinsic_size`)
  and its children are not measured; layout gives the same box and lets the children overflow, so
  invariant A holds. A `<button>` is `replaced` for the content sizes until `#11-button-layout`, and that
  slot changes layout and the measure together.
- `compressible`: rule 3 of §5.2.1 applies. That is an image, an iframe, and a form control of one of
  these kinds: `TextInput`, `Password`, `Email`, `Url`, `Tel`, `Search`, `Number`, `Range`, `Date`,
  `DatetimeLocal`, `Time`, `Week`, `Month`, `File`, `Checkbox`, `Radio`, `TextArea`, `Select`, `Meter`,
  `Progress`. §5.2.2 lists `input` of a type that is not button-like, `select`, `textarea`, `progress`
  and `meter`, which are "considered to be replaced elements for the purpose of the percentage-sized
  replaced element rule". So `compressible` does not imply `replaced`: a `<meter>` and a `<progress>` are
  compressible although `replaced_size` does not answer for them, and their content sizes are the measure
  of their children (their fallback text). Not compressible: `Button`, `SubmitButton`, `ResetButton`,
  `Color` (button-like), and `Output`, which §5.2.2 does not list. `Hidden` is left out. By HTML it
  generates no box; on main it does, because the UA rule `input, textarea, select, button { display:
  inline-block; }` (elidex-style/src/ua.rs) has no hidden exception, so a default hidden input is an
  `inline-block` atomic of natural size zero plus its UA padding and border, 6px wide (derived) in layout
  and in the measure alike. That is `#11-ua-sheet-hidden-elements-incomplete`, and compressibility changes
  no value of a box whose content size is zero. One predicate in elidex-layout-block's helpers.rs, beside
  `control_box` and `is_atomic_inline_element`, holds the list (§10.1 D34); when IBP-classify lands it
  takes that program's answer. A control that is not compressible follows rule 1.
- `transferred_min`: for a box with a ratio (§6.5), the minimum size of the other axis if it is a
  length, taken through the ratio. Only rule 3 reads it. Rule 3 resolves a percentage minimum of the
  opposite axis against zero, so D33's reference does not reach this field.

The contribution, on content-box sizes, where "content" is the content sizes of §5.1:

| Preferred | Box | min-content | max-content | §5.2.1 |
|---|---|---|---|---|
| a length | any | the length | the length | |
| auto | any | content | content | |
| cyclic | not compressible | content | content | rule 1 |
| cyclic | compressible | 0 | content | rules 3, 2 |

Then the maximum: a length caps both; a cyclic maximum caps the min-content of a compressible box at 0
and does nothing else (rules 1 to 3). Then, where a cyclic preferred or maximum size made the min-content
0, `transferred_min` floors it (rule 3). Then `min` floors both, and wins over the maximum (CSS2 §10.4,
as `clamp_min_max`). Then the max is floored by the min, and padding, border and margins are added. The
two sizes go through these steps apart, because the rules differ between them. For a block with
`min-width: 100px` and short text the contribution is now 100; this is new for every caller.

An image of natural size 60×30 with `width: 50%` has contributions 40 / 60 with `min-height: 20px` and
80 / 80 with `min-height: 40px` (derived): the second shows the other axis's minimum raising the
content size too. Layout then resolves a percentage against the real containing block, and "the
contents might thus overflow or underflow" (§5.2.1). So with a cyclic percentage the measure and the
placed box may differ by rule; the ≡ check of §7.7 leaves those cases out and asserts the values.
PR 1 adds no reader of `LayoutBox`: the measure reads styles, natural sizes and the item list.

The content sizes of a replaced box are PR 0's solver's answer on the asked axis. The measure names the
asked axis in an explicit parameter of `used_replaced_size`: the solver solves that axis as if its
preferred size were auto and it had no minimum or maximum, and reads the other axis's preferred size and
limits from the style as layout does (§10.1 D35). No copy of the style is made. The reference passed is
the box's percentage reference with the asked axis indefinite (§10.1 D33): a percentage on the other axis
resolves as in layout, and one on the asked axis is the box rule's. So the other axis's stated size and its
limits reach the asked axis through the ratio (CSS Sizing 3 §5.1, note; CSS2 §10.4), in one function for
layout and the measure. The box rule then applies the asked axis's own limits. For each row of §10.4's
table this gives the solver's width with all four limits (derived; §7.7 case 35 compares them). Layout's
callers of the solver (`layout_block_inner`, `stack_block_children`, positioned layout) pass no axis and
get the result they get on main.

**(b) The entries** — intrinsic/mod.rs:

```rust
/// A box's own sizing on the horizontal or vertical axis (§5.1). Reads the style; walks nothing.
pub fn own_sizing(dom: &EcsDom, entity: Entity, horizontal: bool) -> OwnSizing

/// Min-content and max-content sizes of `entity`'s content box on its own inline axis
/// (CSS Sizing 3 §5.1): preferred size taken as auto, no minimum or maximum, no edges.
/// `reference` is the box's percentage reference (its containing block's physical size,
/// `None` where indefinite); the entry drops the asked axis (§5.2.1).
pub fn content_sizes(
    dom: &mut EcsDom, entity: Entity, reference: Size<Option<f32>>,
    env: &LayoutEnv<'_>, grid: GridIntrinsicFn,
) -> IntrinsicSizes

/// Outer contribution of `child` on its container's inline axis: the box rule over the content
/// sizes, with padding, border and the margins on that axis (CSS Sizing 3 §2.2, §5.2.1).
/// `reference` as for `content_sizes`: the container's content box, where definite.
pub fn intrinsic_contribution(
    dom: &mut EcsDom, child: Entity, container_mode: WritingMode, reference: Size<Option<f32>>,
    env: &LayoutEnv<'_>, grid: GridIntrinsicFn,
) -> IntrinsicSizes
```

The axis is the container's `WritingMode`, not a flag. Since #1131 `intrinsic_on_parent_axis` takes
`parent_mode: WritingMode`, because its orthogonal probe builds `PercentageBasis::new(…, parent_mode)`
(intrinsic/mod.rs), and all its callers pass the container's `style.writing_mode` (intrinsic/block.rs,
table.rs, and grid helpers.rs) (read). `intrinsic_contribution` reaches that probe for an orthogonal
block-level child, so it takes the same value; the horizontal flag is `container_mode.is_horizontal()`.
`own_sizing` keeps its `horizontal: bool`, because it reads no reference.

**The percentage reference** (§10.1 D33). One function derives the reference a box gives its children
(and a box's own size where its style makes it definite), and layout and every measure entry PR 1 adds
call it:

- **`AxisSizing::definite_content_size` (NEW)**, in elidex-layout-block's block/sizing.rs beside
  `specified` and `constrained`:

  ```rust
  /// The box's content-box size on this physical axis where its own style makes it definite:
  /// a finite length, or a percentage of a definite `reference`, under `box-sizing` and clamped
  /// by the box's limits. `None` otherwise. It is the percentage reference the box gives its
  /// children on this axis when no caller assigns one.
  pub fn definite_content_size(&self, reference: Option<f32>, pb: f32) -> Option<f32>
  ```

  Inputs: the box's own style on one physical axis (`AxisSizing::new(style, width)`), the reference the
  box's container gives it on that axis (`None` where indefinite), and the box's padding plus border on
  that axis. The body is today's composition, `specified` then `constrained` with the same reference.
  Layout computes the padding input as today (`block_pb` over `resolve_padding` against the containing
  block's inline size). The measure computes it with a percentage padding as zero (`sanitize_padding`,
  helpers.rs): padding percentages resolve against the containing block's inline size, the size being
  measured, so they are cyclic, and CSS Sizing 3 §5.2.1 rule 4 says "For the min size properties, as well
  as for margins and paddings (and gutters), a cyclic percentage is resolved against zero for determining
  intrinsic size contributions" (`webref body css-sizing-3 cyclic-percentage-contribution`). Layout
  resolves it, so a box with `box-sizing: border-box`, a stated size and a percentage padding on that
  axis gives its children a smaller reference in layout than in the measure (§7.7 case 40).
- **Layout calls it.** PR 1 moves the inline computation of `child_containing_block` in
  `layout_block_inner` (block/mod.rs) into it, so that line becomes
  `block_assignment.reference_or_else(|| axis.definite_content_size(containing_block, pb))`, with no
  change of value (One issue, one way). Layout calls it on the box's block axis. On the inline axis layout
  gives children the used inline size, so an auto-width block is definite there where the function gives
  `None`; no value of PR 1 differs by it, because a child in the box's own orientation is asked on that
  axis, which its entry drops (next bullet), and an orthogonal child takes the probe or counts zero (§7.2).
  PR 1 also moves the three other places in layout that build the same composition by hand (PM 2713;
  §10.1 D36), each still behind its own `reference_or_else` where it has one: `resolved_height` in
  `layout_flex` (elidex-layout-flex lib.rs), the reference a flex container gives its items on the
  vertical axis; `definite_height` in `layout_multicol` (elidex-layout-multicol lib.rs), which calls
  `limits` and `clamp_min_max` itself, the same as `constrained` (`limits` stays, since the balance limit
  and the auto height read `min_block` and `max_block_size` too); and the specified width of a float in
  `layout_float` (block/children/helpers.rs), the box's own size on its inline axis, which the doc
  comment's first sentence covers. Each move is behaviour-preserving: the body is the one each site has,
  with the same reference and padding plus border (read at dabc0feb6). Tests on main that pin each
  site's value and pass unchanged: flex, `column_content_height_drives_basis_and_limit` (border-box
  `height: 40px` with `padding-top: 10px` gives the items a 30 reference) and
  `zero_and_absent_column_height` (elidex-layout-flex tests/references.rs) (not
  `absolute_flex_children_only_use_definite_heights`: positioned layout assigns that container a
  definite height, so `reference_or_else` never reaches the moved code); multicol, `multicol_max_height_includes_padding` (border-box, percentage
  `max-height` clamping a length; elidex-layout tests/references.rs) and `auto_vs_balance_fill`
  (elidex-layout-multicol tests/fill.rs); float, `float_width_is_applied_once` (a percentage width;
  elidex-layout tests/references.rs) and `float_explicit_width_unchanged` (elidex-layout-block
  tests/float_layout.rs). No test on main clamps the flex container's or the float's specified size by
  its own minimum or maximum; §7.7 case 39 guards that part.
- **The cyclic case yields no reference.** `content_sizes` and `intrinsic_contribution` set the reference
  on the axis they are asked about to `None` before anything reads it (CSS Sizing 3 §5.2.1), so the
  function never resolves a percentage on the asked axis.
- **The block content measure of a box B, and the closure of its runs**, call it once per physical axis
  on B's style and B's own reference (as the entry hands it, the asked axis already `None`), and hand that
  one value to the block walk and to the run closure. This is the containing block layout gives a
  block-level child and, through `layout_atomic_items`' `containing_block_size`, an atomic, except
  where B has a percentage padding on that axis under `box-sizing: border-box` and a stated size: the
  measure takes that padding as zero (rule 4, above) and layout resolves it. That case is a difference
  by rule, outside the ≡ check, and §7.7 case 40 asserts its values.
- A caller from layout passes the percentage basis it gives the box (the `basis` of its `LayoutInput`):
  `shrink_to_fit_input` and the item sizing in position.rs.
- **The flex and grid callers pass `None` on both axes in PR 1, as main.** `collect_child_intrinsic_sizes`
  (the flex measure) and the `col_contribs` closure of `compute_grid_intrinsic` call
  `intrinsic_contribution` from PR 1 on (below), and neither holds a reference to hand on. In PR 1
  `content_sizes` reaches the flex, grid and table measures holding the box's reference (an
  `inline-flex` atomic in a run, a flex block child in the walk), and drops it there: its `display` match,
  as `compute_intrinsic_sizes`' is at dabc0feb6, calls `compute_flex_intrinsic`, the `grid` pointer
  (`compute_grid_intrinsic`) and `compute_table_intrinsic`, none of whose signatures takes a reference,
  so `collect_child_intrinsic_sizes` and `col_contribs` have none. PR 5, PR 4 and PR 2 add it to those
  arms. For grid the container's reference would not be the item's anyway: a grid item's reference is
  its grid area, which the column measure has not sized (it resolves tracks against 0). PR 5 and PR 4 replace `None` by the reference
  their layout has (the flex container's content box, the grid area; the table of what is left out).
- `compute_intrinsic_sizes` and `intrinsic_on_parent_axis` keep their signatures and start with no
  reference, as main. Their table callers and the orthogonal probe move to the entries in PR 2 and PR 4.
  The flex caller's entry moves in PR 1 and only its reference waits for PR 5, which deletes the caller
  (§5.3): PR 1 deletes its hand-written margins (§5.3), and the entry PR after it (D21) may change no
  value (D1), so a later move would leave two ways to a contribution until PR 5.

Only a replaced box's content sizes read the reference (the solver's other axis, (a)); a non-replaced
box reads it only to pass it on. So the reference changes a value only where a replaced box has a
percentage size or limit on the axis that is not asked, and its containing block's size there is definite.

Both new entries return zero at `MAX_LAYOUT_DEPTH`, as `compute_intrinsic_sizes` and
`intrinsic_on_parent_axis` do. Those two keep their signatures and return the border-box form of the
contribution (no margins); table cells keep calling the second. `with_inline_margins` goes into
`OwnSizing`. The three places that call `intrinsic_on_parent_axis` and then add margins by hand call
`intrinsic_contribution` instead, with the references above: the block walk of `compute_block_intrinsic`,
`collect_child_intrinsic_sizes`, and the `col_contribs` closure of `compute_grid_intrinsic`
(crates/layout/elidex-layout-grid/src/helpers.rs). `inner_intrinsic_sizes` is deleted; its two callers
ask `content_sizes`. The `grid` parameter is today's pointer; the entry PR removes it (§5.2).

The two callers differ. `shrink_to_fit_input` asks only for a box whose inline size is auto (read). The
item sizing in elidex-layout-grid/src/position.rs asks for every item, and `resolve` of `GridItemSizing`
(block/sizing.rs) reads the answer (`inner_inline`) only on the item's own inline axis, only for an item
that is not replaced, and then by whether the grid area is definite on that axis (read at dabc0feb6, as
#1131 left it):

- *Area indefinite* (the `let Some(available) = available else` branch; an orthogonal item whose inline
  axis runs along rows that are not sized yet): read whenever `specified(None, pb)` of `AxisSizing` is
  `None`, that is the preferred size is not a finite length. A percentage counts as auto here. Stretch
  and subgrid are not read in this branch.
- *Area definite*: read when the axis is not subgridded, the item is not stretched with neither margin
  auto, and `specified(Some(available), pb)` is `None` (auto, or a value that does not
  resolve; a percentage resolves against the area and does not read it).

Today an unused answer is cheap, because `explicit_intrinsic` returns a stated width at once;
`content_sizes` walks the content and can reach a probe. So that condition becomes one function of
`GridItemSizing`, derived from `resolve` as it stands on the main PR 1 starts from and covering both
branches, read by `resolve` and by the caller; the caller asks only when it holds.

`collect_grid_items` wrote the blockified `display` back to each item's style, and the grid measure
called it (read). The atomic term brings the measure to an `inline-grid` in a run, so PR 1 moved that
write into `layout_grid`: the collector classified on its local copy, and the measure wrote no style.
The writer-removal PR (PM 2755) removed the write from layout too. No value changes: `compute_intrinsic_sizes` picks the same
content measure for an inline-level `display` and its block-level twin (read).

**(c) The inline measure** — inline/measure.rs. L1's first font PR (#1100) edited this file: text is
measured with `measure_on_axis(font_db, &params, word, axis)`, and the font is selected per grapheme in
elidex-shaping (read). The line feed and `br` PR (#1073) is on main too: the collector emits a `br` as a
text item that holds one line feed, and the max-content pass starts its sum again at each mandatory
break (`trim_mandatory_break`). PR 1 is written on that code and fixes only what it does to it:

- **One function over collected items.** Today `min_content_inline_size` and `max_content_inline_size`
  each collect the items and pass over them. PR 1 leaves one function. It takes the item list
  `collect_inline_items` returned, which is the list layout packs, and it takes no `EcsDom`:

```rust
/// Min-content and max-content inline sizes of the items of one inline run.
/// `atomic` gives the outer contribution of an atomic inline on this context's inline axis.
pub(crate) fn inline_content_sizes(
    items: &[InlineItem],
    // ... what the text measurement needs (on main: font_db: &FontDatabase)
    atomic: &mut dyn FnMut(Entity) -> IntrinsicSizes,
) -> IntrinsicSizes
```

  A caller collects with `&EcsDom` and then calls it; the items own their data, so a caller that holds
  `&mut EcsDom` can use it inside `atomic`. The two old names and their re-export in inline/mod.rs go.
- **PR 1 measures no text.** It takes text widths and break points from what the two earlier PRs leave
  in this file and changes neither, so the sizes of a run that holds only text are the same before and
  after PR 1.
- **Lines and pieces.** The items are cut into *forced lines* at each forced break. Inside a forced
  line, a *piece* is a longest stretch in which layout takes no soft wrap opportunity. An atomic's size
  in a sum is its max-content contribution for max-content and its min-content contribution for
  min-content; a placeholder (`InlineItem::Placeholder`) adds nothing.

  | | of a forced line | of the run |
  |---|---|---|
  | max-content | the sum of its text and atomics | the largest forced line |
  | min-content | its largest piece, a piece being the sum of its text and atomics | the largest forced line |

  Where wrapping is allowed there is an opportunity before and after each atomic (§7.3), so an atomic
  is a piece of its own. Where layout does not wrap, the forced line is one piece, and min-content is
  the sum of the min sides: the max-content is never copied into the min-content. Which opportunities
  layout takes is read from the item list and from the break finder layout uses; PR 1 adds no reading
  of `white-space` of its own (§7.3).
- The result's max is floored by its min, and both by zero, at the end and not per item: a negative
  margin makes an atomic's outer size negative, and it takes from its line's sum as it does in layout.

**(d) The block measure: one walk, runs and blocks** — intrinsic/block.rs. Today the mixed branch of
`compute_block_intrinsic` measures every child in a loop, block-level or not, and then hands the same
whole list to the inline measure (read). PR 1 replaces both passes by one walk that sees each child
once, the way `stack_block_children` (block/children/stack.rs) lays them out:

- One function says of a child which of three it is: not placed (`display: none`, absolutely
  positioned, which includes `fixed`), block-level (`is_block_level`), or inline-level.
  `stack_block_children` and the measure both call it; neither keeps tests of its own.
  `stack_block_children` still records the static position of a child that is not placed. Where an
  inline-level child's being atomic matters (the floor below, and the full measure of a direct atomic),
  the walk asks `inline_child(..) == InlineChild::Atomic` (inline/collect.rs), the predicate the collector
  uses, and never `display` alone: since II-1 a `display: inline` replaced element or widget is atomic too.
- Consecutive inline-level children are one run. A block-level child ends the run (CSS2 §9.2.1.1, the
  section `flush_inline_run`'s callers cite). A child that is not placed does not end it. A float is a
  block-level child here, as on main.
- A block-level child gives `intrinsic_contribution`. A run gives (c), called with a closure over
  `intrinsic_contribution` for the run's inline axis and an environment marked "no probe" (§7.2).
- **Sizes add inside a run; between runs and blocks the largest wins**, for both sizes. A 40px
  `inline-block`, an empty block and a 60px `inline-block` give 60, not 100. The same holds for text:
  `x`, an empty block, `x` has a max-content of one `x`, where main adds the two (read: the second pass
  sums the whole list).

Inside a run the measure reads layout's item list and adds no rule of its own.
`collect_inline_items_inner` walks into every element of a run that is not atomic, also one whose
`display` is block-level (read); splitting such a block out is
`#11-block-in-inline-anonymous-block-split`. The list carries no edges of an inline box (read:
`StyledRun` has no box-decoration data; the line-box memo's PR-1a adds markers and PR-1b their edges),
and layout gives them no advance. By CSS2 §9.4.2 a `span` with 10px of edges on each side round a 40px
`inline-block` is 60 wide. PR 1 gives 40, what layout places, and leaves the edge term to PR-1b.

**What main's loop gave a direct inline-level child is kept.** In a box that has a block-level child,
main's loop measures every other child on its own too (read), and two values would fall without it:

- A `span` that is a direct child gets its edges and margins plus its own text. PR 1 keeps that as a
  floor of the run's sizes: for each element that is a direct child of the run and that `inline_child`
  does not call `InlineChild::Atomic`, its inline-axis padding, border and margins plus the sizes of its
  own items with atomics counted zero. It reads no `width` of the `span` and measures no atomic twice: a
  direct `<img style="display:inline">` or a default `<meter>` is atomic by `inline_child`, so it gets no
  floor of a `span` beside its atomic term (case 36). PR-1b deletes the floor.
- An atomic that is a direct child is measured in full, probes included. For it the closure leaves
  the "no probe" mark off, so its value and its probes are main's (§7.2).

The text branch of `collect_child_intrinsic_sizes` calls (c) the same way. `max_content_width` (floats
and positioned boxes) holds only `&EcsDom` (read). It calls (c) on its collected items with a closure
that returns zero and keeps its slot comment; PR 3 deletes it. So a float or an absolutely positioned
box whose only content is an image or an `inline-block` stays 0 wide until PR 3 (§10.1 D17). The doc
comments in measure.rs that say atomics contribute zero go, and so does the slot comment in
`compute_block_intrinsic`.

### §7.2 Depth, and no new way into a probe

An atomic's contribution is `intrinsic_contribution` with `env.deeper()`, the step a block child takes;
every entry returns zero at `MAX_LAYOUT_DEPTH`. Inline elements between the container and the atomic
add no depth to `env`: `collect_inline_items_inner` has its own counter with the same limit, and at the
limit the atomic is absent from the measure and from layout alike.

**The measure calls layout in one place**: the orthogonal branch of `intrinsic_on_parent_axis`, which
measures the child and then lays it out as a probe to read its block extent (read; it is the only
`LayoutInput::probe` under intrinsic/). **A probe measures**: inline layout lays out each atomic with
no assigned size (`layout_atomic_items`), and the orchestrator fits an auto-width atomic by measuring
it (`shrink_to_fit_input`), also under `is_probe` (read).

Take the *alternating chain*: an auto-width `inline-block` A₁ whose only child is a block B₁ in the
orthogonal writing mode, whose only content is an `inline-block` A₂ in B₁'s mode, and so on for n
levels, with a 10×10 box inside Bₙ. Its counts are derived from the functions above, not run.

- **Main already doubles at each level.** A layout of Aₖ fits it, which measures it, which probes Bₖ;
  then it lays Aₖ out, which lays Bₖ out again; each of the two lays out Aₖ₊₁. For n = 12, one layout
  of A₁ lays the innermost box out 4096 times and fits A₁₂ 2048 times.
- **The atomic term alone would add a third way down**: the measure of Bₖ would also measure Aₖ₊₁
  through its run. One measure of A₁ would measure the innermost box 28 657 times, against 1024 on main.
- **Handing the measured value to the probe does not stop it.** The value the measure of Bₖ holds is
  Bₖ's. The fits inside the probe are of Aₖ₊₁ and of every atomic below it. Feeding Aₖ₊₁'s fit alone
  leaves the layout of Aₖ₊₁ to fit Aₖ₊₂, and the count still doubles per level. Only a value kept for
  every box under the probe stops it: the kept contribution of §10.1 D5 (for what a value kept within one pass relies on, and what it waits for, see D5 as corrected by PM 2752 and PM 2767).

So PR 1 adds no way in. **The measure enters a probe exactly where main's does.** The closure of
§7.1(d) marks the environment "no probe", the mark travels with `deeper()`, and under it the orthogonal
branch returns zero without measuring or laying out. One rule covers the orthogonal atomic itself and
an orthogonal box anywhere inside an atomic. The mark is off where main's measure already goes: for a
measure layout asks for directly (a fit, a grid or flex item), and for an atomic that is a direct child
of a box with a block-level child (§7.1(d)).

This is sound because the mark is read in the one place the measure can enter layout, and it is set on
every path main's measure does not have. The measures layout asks for are the same calls as on main,
and each runs the same probes: the block walk reaches the same block-level children and the same
direct inline-level children, and only the other atomics of a run are new. So layout runs as often as
on main, in every tree, and no value that came from a probe falls. For the chain the numbers stay 4096
and 2048, and a measure of a block that holds only A₁ reaches no probe. What PR 1 adds is measure work
without layout (§9).

The gap: an atomic's contribution leaves out an orthogonal box inside it, where main leaves out the
whole atomic. A shrink-to-fit box round A₁ is 0 wide while A₁ is 10 wide, as on main. PR 4 lifts it
with the block-extent question (§8, §10.2 D30). Main's own doubling, and its third way down in a box
with a block-level child, are §10.2 D31.

A probe is not a read: under `is_probe`, `layout_block_inner` still writes a `LayoutBox`, inline layout
clears earlier `InlineFlow`s, and `dispatch_inner` runs `ensure_table_wrappers`, which changes the tree
(read). PR 1 adds no way into a probe; case 31 compares components and tree before and after.

### §7.3 Line breaking, white space and writing modes (earlier §7.3 to §7.6)

CSS Text 3 §5.5: "there is a soft wrap opportunity before and after each replaced element or other atomic
inline", and out-of-flow boxes and inline box boundaries introduce none. In layout an atomic is one pack
item (`build_pack_items`), and `place_item` starts a new line before any item that does not fit on a
line that already holds something (read). So where wrapping is allowed an atomic is a piece of its own.

One rule is not in layout today, and the measure follows layout (invariant A):

- No opportunity between an atomic and an adjacent character of class GL, WJ or ZWJ, U+00A0 excepted.
  The line-box memo owns the rule.

Two rules are in both. The box around a space that disappears at the break, else the nearest common
ancestor of the two items, decides whether a line can start between them (CSS Text 3 §5.5). Text does not
wrap inside under `nowrap` or `pre`: case 19 passes.

When the min-content prerequisite PR (§6.3) joins text across items, text is never joined across an
atomic: that guard is that memo's cell 25f, and case 12 gives it a base that is already green.

PR 1 changes no white-space handling. `collapse_inline_whitespace` keeps a collapsible space after an
atomic and drops leading white space of a run (read). A collapsible space at the end of a run is added
to max-content but hangs in layout: the prerequisite PR's instance 5, there today for text. A run that
ends in an atomic and a space now shows it (case 28), and that plan takes the case.

In a vertical inline formatting context layout takes the atomic's physical height as its inline size
(`layout_atomic_items`). `intrinsic_contribution` with a vertical `container_mode` gives the same
for an atomic in the container's orientation: the box rule reads `height`, `min-height`, `max-height`
and adds the top and bottom margins. An orthogonal atomic counts zero by §7.2. An orthogonal
block-level child that the block walk reaches takes the probe as today.

### §7.7 Tests

**Where.** Values of the measure, every count, and every case that builds a `FormControlState`: in
elidex-layout-block, which holds the counters and depends on elidex-form (read: its Cargo.toml). The
orchestrator does not see elidex-layout-block's `#[cfg(test)]` items and has no dependency on
elidex-form (read). Cases that need the orchestrator's fit, a grid or a table are in
crates/layout/elidex-layout, and count only what that crate's own code does (fits, dispatches of a
tracked entity, as its `TRACK_CHILD` does today).

**Fixed conditions.** D is a `<div>` with `display: block`, the measured box unless the case names
another. `ib(W)` is `<i style="display:inline-block;width:Wpx;height:10px"></i>`. `img` is an `<img>`
with a decoded 60×30 picture and `display: inline-block`, unless the case sets another. Text uses the
tests' font; `w(t)` is the measured width of `t`, and each test that uses `x` or a space asserts
5 < `w(x)` < 50 and `s` = `w(" ")` > 0 first. Values are min-content / max-content of the border box
in px. "Before" is the main PR 1 starts from (§7.8 runs it); "same" marks a control or a guard. Cases
marked ≡ also lay D out at a zero and at a very large width and assert that the widest line equals the
measured value (invariant A as a test); they need fact 3 of §6.1.

| # | Fixture | Expected | Before PR 1 |
|---|---|---|---|
| 1 ≡ | D > `ib(40)` | 40 / 40 | 0 / 0 |
| 2 | Row 10's fixture: a grid item, `display: block`, whose only child is D of case 1 | item's used width 40 | 0 (measured at 3fb1140d) |
| 3 ≡ | D > `ab`, `ib(40)`, `cd`, `ib(60)` with `margin: 0 5px`; no spaces | max(70, w(ab), w(cd)) / w(ab) + w(cd) + 110 | max(w(ab), w(cd)) / w(ab) + w(cd) |
| 4 ≡ | D > `img` | 60 / 60 | 0 / 0 |
| 5 | D > `img` with `width: 20px`; with `height: 15px` only; with `display: block; width: 20px` | 20 / 20; 30 / 30; 20 / 20 | 0 / 0; 0 / 0; 20 / 20 (since PR 0 `explicit_intrinsic` asks the solver; 60 / 60 before it) |
| 6 | D > E, an auto-width box holding `x`: E `inline-block` with `min-width: 100px`; with `max-width: 5px`; E `display: block` with each | 100 / 100; 5 / 5; 100 / 100; 5 / 5 | 0 / 0 twice; w(x) / w(x) twice |
| 7 | D > one atomic per percentage placement of §7.1(a): `width`, `max-width`, `min-width`, margin and padding, on `img` (compressible) and on an `inline-block` holding `x` (not); and `img` with `width: 50%` and `min-height` 20px, 40px | `img`: 0 / 60 for `width` and `max-width`, 60 / 60 for the others; the other box: w(x) / w(x) in all; 40 / 60; 80 / 80 | 0 / 0 |
| 8 (≡ for the first two) | D > a control with no padding or border, `inline-block`: text input; `<button>`; then each with `width: 50%`, and `<output>` with `width: 50%`, empty and holding `x`; a text input with `width: 50%; padding: 0 3px; border: 1px solid` | 173 / 173; 54 / 54; 0 / 173; 54 / 54; 0 / 0 and w(x) / w(x); 8 / 181. Since II-1 `<output>` is `ControlBox::Ordinary`: `replaced_size` does not answer for it, so it is a non-replaced `inline-block`, rule 1 makes its cyclic `width` auto, and its contribution is the measure of its children (derived) | 0 / 0 |
| 9 ≡ | D with `writing-mode: vertical-rl` > `ib(40)` (height 10, same mode by inheritance) with `margin: 3px 0` | 16 / 16 | 0 / 0 |
| 10 ≡ | D > P `inline-block` > `span` without edges > `ib(40)`; D and P measured | 40 / 40 both | 0 / 0 |
| 11 | D > `ib(40)` with `position: absolute`; `position: fixed`; `display: none`; `position: relative` | 0 / 0 three times (same); 40 / 40 | 0 / 0 |
| 12 | D > `a`, `ib(0)`, `b` | min = max(w(a), w(b)), not their sum | same (guard) |
| 13 | D > `ib(30)`, one space, `ib(30)` | 30 / 60 + s | 0 / s |
| 14 | A `display: table-cell` box, a flex item and a grid item, each `display: block` where it applies, each holding one `<img>` with `display: inline`: the content sizes of that box | 60 / 60 | 0 / 0 |
| 15 ≡ | D > `<img>` with `display: inline`; the same with `width: 20px` | 60 / 60; 20 / 20 | 0 / 0, box on the line at 60 and at 20 |
| 16 | A `float: left` box and a `position: absolute` box, both `display: block`, each holding `ib(40)`; each holding `img`: used content width | 0 (same; PR 3 turns it) | 0 |
| 17 | 12 auto-width `inline-block`s nested, the innermost holding `ib(10)`. Calls of the inline measure during one measure of level k (elidex-layout-block); fits per level during one layout (orchestrator) | 13 − k, for k = 1 and k = 6; value 10 / 10; one fit per level | 1 call, 0 / 0; one fit per level |
| 18 ≡ | D > `<iframe>` with `display: inline`, no size set | 300 / 300 | 0 / 0, box on the line |
| 19 | Only if layout does not wrap under `nowrap` and `pre` on that main (§7.3). D with `white-space: nowrap` > `ib(30)`, space, `ib(30)`; D with `white-space: pre` > `ib(40)`, `ib(60)` | 60 + s / 60 + s; 100 / 100 | s / s (the text alone, on one line); 0 / 0 |
| 20 ≡ | D > `ib(40)`, an empty block, `ib(60)` | 60 / 60 | same (guard: adding across the block gives 100) |
| 21 | D > a block with `width: 50px` holding `ib(200)`, then `x` | 50 / 50 | same (guard: nothing inside a sized block reaches its parent's run) |
| 22 | D > `x`, an empty block, `x` | w(x) / w(x) | w(x) / 2·w(x) |
| 23 | D with `white-space: nowrap` > `img` with `width: 50%`, `ib(40)`, no space | 40 / 100 with or without the nowrap fix (a max-content copied into min-content gives 100 / 100) | 0 / 0 |
| 24 | A mixed chain 12 deep: at each level an empty block beside an auto-width `inline-block` that holds the next level; innermost `ib(10)`. Measures of the innermost box during one measure of the outermost | 1; value 10 / 10 | same (guard: a walk that measured the `inline-block` in the child loop and again as an atomic gives 2048, derived) |
| 25 | D with `height: 40px` > `img` with `display: block; height: 50%`; D > P `inline-block` with `height: 30px` > `img` with `height: 100px; max-height: 100%`, P measured | 40 / 40, placed 40 wide; 60 / 60, placed 60 wide. The height percentage is on the axis not asked, so it is not cyclic (CSS Sizing 3 §5.2.1), and it resolves because the containing block's height is specified explicitly (CSS2 §10.5 for `height`, §10.7 for `max-height`), and the width follows the used height through the ratio (CSS2 §10.3.2; §10.1 D33). PR 1 closes `#11-replaced-percentage-height-ignored` | 60 / 60, placed 40 wide (#1131 resolves it in layout); 0 / 0, placed 60 wide (the image's own measure gives 200) |
| 26 ≡ | D > `ib(40)`, `<br>`, `ib(60)`; D with `white-space: pre` > `ib(40)`, a line feed, `ib(60)` | 60 / 60 each | 0 / 0 each |
| 27 | D > `ib(10)` with `margin-right: -30px`, `ib(60)`, `ib(40)` | 60 / 80 (a floor at zero per item gives 60 / 100) | 0 / 0 |
| 28 | D > `ib(40)`, space, an empty block, space, `ib(30)` | 40 / 40 + s; 40 / 40 is the prerequisite PR's (§7.3) | 40 / 40 |
| 29 | D > `ib(40)`, space, `<span style="display:contents">` holding a `position: absolute` box of width 200 and a `display: none` box of width 100, space, `ib(30)`; the same with `position: fixed`; with `ib(200)` and `position: relative` in the span's place | 40 / 70 + s twice (one run, one space); 200 / 270 + 2s | 0 / s; 0 / s; 0 / 2s |
| 30 | P `inline-block` > a `float: left` box 40×10, a `float: right` box 60×10; P measured | 60 / 60 (same; 60 / 100 is PR 3's, §8) | 60 / 60 |
| 31 | The alternating chain of §7.2, n = 12, A₁ inside D. (a) elidex-layout-block, one measure of D: probes, measures of the innermost box, and a comparison of every entity's children, `ComputedStyle`, `LayoutBox` and `InlineFlow` before and after. (b) orchestrator, one layout: dispatches of the innermost box, fits of A₁₂. (c) orchestrator: the same comparison between a layout, and a measure of A₁ followed by a layout | (a) 0, 0, equal, value 0 / 0. (b) 4096, 2048 (derived). (c) equal | (a) same. (b) same: PR 1 must not change them. (c) same |
| 32 | D > an empty block, then `<span style="padding:0 5px;border:2px solid;margin:0 3px">` holding `ib(40)`; the same with the span empty; D > an empty block, then an auto-width `inline-block` holding a `vertical-rl` block that holds a 10×10 box, with the probes of one measure of D | 40 / 40 (60 is PR-1b's); 20 / 20 (the kept floor); 10 / 10 with 1 probe (the kept measure) | 20 / 20; 20 / 20; 10 / 10 with 1 probe |
| 33 | `GridItemSizing`'s condition (elidex-layout-block), on a definite area: an item with `width: 50px`; a stretched item; a replaced item; an auto-width item with `justify-self: start`; an item with `width: 50%`. On an area indefinite on the item's inline axis: a `vertical-rl` item in a horizontal grid with `height: 50%`; the same item stretched; the same with `height: 50px`. And in the orchestrator: a grid > an item with `width: 50px` > a `vertical-rl` block of width 200 | no, no, no, yes, no; yes, yes, no; used width 50, and dispatches of the vertical block as on that main (§7.8) | n/a (new function); 50, same |
| 34 | D > `<span style="display:inline-grid">` > `<i style="display:inline;width:20px">`, styles set by hand, not blockified. One measure of D | 20 / 20; the `<i>`'s `display` still `inline`; tree equal | 0 / 0 |
| 35 | Each fixture of §6.5's table that has no percentage, as a block child of D: D's measure against the placed box. Its `<button>` fixture is the first test of that fixture (§6.5) | equal, at the "Expected" border-box width | same (guard: since PR 0 `explicit_intrinsic` asks the solver, so main is equal too; PR 1 must keep it through the solver's axis parameter and the box rule, §10.1 D35) |
| 36 | D > an empty block, then `<img style="display:inline">` as a direct child | 60 / 60, not 60 plus a `span` floor | same (guard: main's loop measures the image as a child) |
| 37 ≡ | D > a `<meter>` at UA style (`display: inline`) holding `x` | w(x) / w(x), plus the meter's padding, border and margins on that axis (none in the UA sheet) | 0 / 0 |
| 38 ≡ | D > a `<button>` with no padding or border holding `<span style="display:inline-block;width:200px"></span>` | 54 / 54: the button's box, not the child that overflows it. Engine-defined until `#11-button-layout`, under which a button is sized from its children; whichever of PR 1 and that slot's PR lands second updates this expected value and §7.1(a)'s button bullet | 0 / 0 |
| 39 | Orchestrator, in a block 200px wide and `height: 200px`. A flex container with `flex-direction: column; box-sizing: border-box; padding-top: 10px; height: 50%; max-height: 60px` > an item with `height: 50%`; the same container with `height: 20px; min-height: 40px` and no padding. A `float: left` box with `box-sizing: border-box; padding-left: 10px; width: 50%; max-width: 60px`; the same float with `width: 20px; min-width: 40px` and no padding. Used content sizes | container height 50, item height 25; 40, item 20. Float width 50; 40 | same (guard: no test on main clamps these two sites' specified size by the box's own limits; D36's move of `resolved_height` and of `layout_float`'s width must keep them) |
| 40 | D > P `inline-block` > B `display: block; box-sizing: border-box; height: 40px; padding-top: 10%` > `img` with `display: block; height: 50%`; P measured, D laid out | P 40 / 40, P placed 40 wide; the image placed 36 × 18 (B's padding-top 4 in layout, so B's content height 36). Not ≡: the measure takes B's padding-top as 0 (CSS Sizing 3 §5.2.1 rule 4, §7.1(b)) and gives the image a reference of 40, layout resolves it. A documented difference by rule | 60 / 60 (the measure ignores the image's percentage height, as case 25's first fixture), P placed 60 wide, the image placed 34 wide |
| 41 ≡ | F `display: inline-flex` (row, `nowrap`) > two `<div>`s, each with `margin: 0 5px; min-width: 100px` holding `x`; F's content sizes, and D > F measured | 220 / 220 for F and for D: each item is 100 by the box rule plus its 10 of margins, from `OwnSizing` only (a margin left in `collect_child_intrinsic_sizes` as well gives 240 / 240) | F 2·w(x) + 20 / 2·w(x) + 20; D 0 / 0 |

Values in cases 36 to 41 are derived, and §7.8's "Before" run confirms them. No flex test on main puts
an item's margin into the flex measure (searched: the tests that call `compute_intrinsic_sizes`,
`intrinsic_on_parent_axis` or `shrink_to_fit`, and every test with `InlineFlex`), so case 41 is new. Case 37 is an atomic that is
neither replaced nor `inline-*` (a default `<meter>` or `<progress>` lays out its fallback text as an
`inline-block` `<span>` would); case 38 is a `<button>` sized as a replaced box that lays out a child wider
than its natural size. II-1 made an inline `<iframe>` atomic (`is_replaced` answers for `IframeData`), so
case 18 is written. Existing tests of text in one run must pass unchanged.

### §7.8 Checked on main before code

PR 1's plan was written against the planning base, and the work it waits for landed between it and
dabc0feb6 (§6.1). This revision restates the plan for dabc0feb6 by reading; nothing was run. Before code
the driver runs these on the main PR 1 starts from, and brings a difference to the PM instead of working
round it:

| Check | If it does not hold |
|---|---|
| The inline measure and inline layout take text widths from the same measured runs | ≡ cases with text fail for a reason that is not PR 1's; the difference goes to L1 |
| An inline `<img>` with a decoded picture is an `InlineItem::Atomic` (fact 2); whether an inline `<iframe>` is. Holds by reading at dabc0feb6 (`inline_child`, `is_atomic_inline_element`), so cases 14, 15 and 18 are written; the run confirms it | Cases 14 and 15 cannot be written and PR 1 waits; case 18 is red or a control |
| An `inline-block` with a set width, alone on a wide line, has a margin box of its own width (fact 3) | The ≡ cases cannot pass; PR 1 waits |
| A line feed under `white-space: pre` reaches the measure as a mandatory break inside a text item | Case 26's second fixture goes to the PM |
| A `<br>` reaches the measure as an item that holds a mandatory break, apart from the line feed case | Case 26's first fixture goes to the PM |
| Whether layout still wraps under `nowrap` and under `pre` | Case 19 is in or out, and §7.3 reads accordingly |
| PR 0's solver has the contract of §6.5. It has no way to solve one axis as if its preferred size were auto and it had no limits (read: `used_replaced_size` reads both axes' sizes and limits from the style); PR 1 adds that as an explicit parameter (§10.1 D35, PM 2712) | Decided: not a copy of the style (D35) |
| Cases 31(b), 31(c) and 33's dispatch count, run on that main | The numbers become that main's; a difference in 31(c) on main is main's defect and goes to the PM |
| The "Before PR 1" column, by running the new tests on that main | The column is corrected in the PR's description; a case that is already green becomes a guard |

## §8. The later units in outline

Their own plans follow. This section fixes what the umbrella must, and names the constraints each plan
has to meet. The examples are derived from the code and the specifications, not run.

**PR 5 (flex).** The flex measure reads the item list flex layout reads. Items are measured, not probed.
The container's intrinsic main sizes follow CSS Flexbox 1 §9.9.1.1 (§10.1 D8); §9.9.1.2 is not built. The
plan names its supported-surface tests, and they include the two cases §9.9.1.1 says the algorithm is
designed for: all items inflexible (the sum of their flex base sizes), and all items flexible with flex
factors of 1 or more (the sum of their max-content contributions). At the exit gate's site check (G3), a
difference in appearance whose only cause is §9.9.1.1 against §9.9.1.2 is not counted as a problem: G3's
rule is that the specification and the principles decide what a problem is. Constraints for the plan:

- *Three numbers, three rules.* An item with `width: 100px`, content sizes 20 / 60, no ratio and
  `flex: 1 1 content`: its flex base size is 60 (§9.2, from the content sizes, before its minimum and
  maximum); its automatic minimum is 20 (§4.5, the content size suggestion capped by the specified size
  suggestion); its main-size contribution is 100 (§9.9.3, the larger of the outer max-content size and the
  outer preferred size). One clamped number cannot give all three; the content sizes and `OwnSizing` do.
- *Which items have an automatic minimum.* §4.5 gives it to an item whose overflow is "non-scrollable".
  `compute_automatic_minimum` returns 0 for any overflow that is not `visible` (read), so `overflow: clip`
  (CSS Overflow 3 §3.1) gets 0 where the example above gives 20.
- *Replaced items* take the smaller of the content and the transferred size suggestion; other items the
  larger (§4.5). Which items are replaced is the plan's to state: `GridItemSizing.replaced` (position.rs, from
  `get_intrinsic_size`) and `replaced_size` are true for a `<button>`, which HTML does not treat as
  replaced (§7.1(a); `#11-button-layout`). That is PR 5's and PR 4's, not PR 1's.
- *Columns.* The main axis of a column container is not the container's inline axis, so an item's main
  size is a block extent (the third question of §5.1, PR 4's; PR 5's plan says what it does before PR 4).
  The layout umbrella (§5.1 there) fixes the direction: for a column the probe in `collect_flex_items` stays,
  made at the item's cross size (stated; the container's inner cross size less the item's cross margins for a stretched item of a single-line
  container with a definite cross size, CSS Flexbox 1 §9.8 item 3; else fit-content from the measure), and the
  measuring call of `layout_items_cross` goes where the item's inline size does not depend on its block size.
  In a column the probe of `compute_automatic_minimum` goes too: the minimum comes from the same layout as the
  base size, or from a rule PR 5's plan states (umbrella §5.1 (c)).
  A multi-line column container's inline size is its cross size, §9.9.2, not the largest item:
  `compute_flex_intrinsic` gives 20 for two 20px columns.
- *Tables and table parts inside an item*: §6.1.
- Row 7 (gaps) is right on main; PR 5 pins it.

**PR 4 (grid).** Items are measured, not probed; rows 1, 2 and 3/4. Constraints for the plan:

- *A track's base size is not the min-content contribution.* `resolve_intrinsic_sizes`
  (elidex-layout-grid/src/track.rs) sets the base of an intrinsic track from the item's `min_content`
  (read). Today that is the 1px probe. With a true min-content it is wrong: in a 50px grid with one auto
  column, an item with `width: auto`, `min-width: 0` and a content minimum of 100 has a minimum
  contribution of 0 (CSS Grid 2 §12.5: the outer size "that would result from assuming the item’s used
  minimum size as its preferred size"), and the base would become 100. Under a min-content or max-content
  constraint the track takes the limited min-content contribution instead. §6.6 gives the automatic
  minimum only to an item that is not a scroll container, spans a track whose minimum is `auto`, and, if
  it spans several, spans no flexible one.
- *Rows need a block extent at the column's width.* `measure_item_content` reads both physical axes off
  its two probes, and `layout_grid` sizes columns and rows from them apart (read). The measure's two
  numbers are on one axis only. The same text in a 30px column and in a 100px column has the same inline
  sizes and different row heights. CSS Grid 2 §12.1 sizes columns first, then rows from the items at
  those column widths, and columns again if that changed them. In a vertical grid the axes swap. The plan
  says at which step the block extent is got (the third question of §5.1), with what input, and what is
  kept between steps. Item placement in position.rs comes after the rows are fixed and cannot supply it.
- *Subgrid.* The probes pass the parent's subgrid tracks down (`probe_subgrid`); the measure must not
  lose them.
- *Orthogonal boxes below an atomic, and the block-extent question* (§7.2). PR 4 lifts PR 1's zero. On
  main the alternating chain already lays its innermost box out 2ⁿ times, and feeding one level's size
  to the probe does not change that. The plan shows a design in which a probe never measures a box that
  was measured before it: a block-extent question that needs no fit inside. PR 4 builds no kept value;
  a value kept per box is K0/K1 of the layout umbrella or the kept contribution of §10.1 D5, and the PM
  opens it (§8 there). If the question cannot give the bound, PR 4 pins the count and the shape goes to
  `#11-kept-layout-result-shapes-above-constant`. It carries a count test on the alternating chain with a bound that is not exponential,
  tests where the available space of CSS Writing Modes 4 §7.3.1 is definite and where it is not, and
  the comparison of case 31(c). The writer-removal PR before it (§6.3).

**PR 2 (tables).** The measure entry is already handed down, so the table crate owns its measure and
calls the entry for a cell. One column measure in the table crate, following CSS Tables 3 §3.8.2 and
§3.8.3: spans taken in increasing order, `col` and `colgroup` widths, cell intrinsic offsets for both
border models, and the total horizontal border spacing with both outer edges. `layout_table` and the
table content measure both read it, so a table and an `inline-table` with the same content have the same
columns. Then §3.9.1 for the used width (CAPMIN from the captions' contributions), and auto margins
centred as §3.1 says. Axes for its edge matrix: measure (cell, span, `col`, caption, percentage) × writing
mode × border model × fit target (none, shrink, grid area). Constraints for the plan:

- *A cell needs its content sizes, not its contribution.* A cell with `width: 20px` that holds an 80px
  box that cannot break has an outer min-content width of 80; one with `width: 100px` and a content
  minimum of 20 has 20 (main's minimum of such a cell stays until this PR; §3.8.2: "max(min-width, min-content width)", with `width` entering only the
  max-content width). The contribution of §5.1 gives 20 and 100. So the column measure asks for content
  sizes and `OwnSizing`. In collapsed-borders mode the cell's border is half the winning border.
- *A table's stated width does not skip its measure.* A table with `width: 20px` and a GRIDMIN of 80 is
  80 wide (§3.9.1). PR 2 makes a table box's minimum content-based in the box rule.
- *The distribution is in scope.* `auto_column_widths` (elidex-layout-table/src/algo.rs) rebuilds column
  minimums and maximums from the cells, then adds the excess in equal parts or interpolates once (read).
  A 200px table with two unconstrained columns of max-content 30 and 70 gets 80 / 120; §3.9.3.2 gives
  60 / 140. PR 2 computes the column measures once and rewrites the distribution of §3.9.3 on them.

**PR 3 (floats and absolutely positioned boxes).** Both fit with the one function (invariant E).
Constraints for the plan:

- *The available size is worked out where the insets are known.* `layout_absolutely_positioned` gives its
  callback the containing block's physical width and the box's edges only; the fixed insets, the margins
  and the static position are dropped (the plan review's reading of positioned/layout.rs and
  constraints.rs; not read for this memo). In a 100px containing block, with `left: 30px`, `right: auto`,
  5px margins and content sizes 20 / 120, the fit is 60 (CSS2 §10.3.7). With all three auto the static
  position comes first; with both insets set there is no fit.
- *A float's edges are taken off once.* `layout_float` already takes its margins, padding and border off
  the available size (read); `fit_inline_content` does the same, so only one of them may.
- *Floats side by side.* A shrink-to-fit box that holds a 40px `float: left` box and a 60px
  `float: right` box has sizes 60 / 100, and so have two left floats (the plan review's examples,
  derived). With `clear: left` or `both` on the second of two left floats it is 60 / 60; with
  `clear: right` only, 60 / 100. A 60px in-flow `inline-block` after a 40px float needs the room beside
  it too. Main and PR 1 give 60 / 60 for all of them (§7.7 case 30). CSS2 §9.5.1 (rules 2, 3 and 8) and
  §9.5.2 place the floats; §10.3.5 says CSS 2 does not define the exact algorithm for the two widths, so
  the plan states its rule: the block measure keeps, per side, the width floats hold together since the
  last clear. This is apart from a float's own auto width and from the exclusion of positioned boxes.
- Vertical writing modes with a containing block that is not square, and right-to-left.
- Table parts inside the float, before fixup: as for PR 5 (§6.1).
- The plan names which of L1's positioning follow-ups it expects to meet (§6.2, §10.1 D13).
- *Two PRs.* PR 3a is the floats (`layout_float`), PR 3b the absolutely positioned boxes, after L1's OP1;
  3b deletes `max_content_width`. No new caller of it comes in between.
- *`text-indent`.* PR 3 keeps the tests of the indent of auto-width floats and absolutely positioned
  boxes (`indent_auto_float_and_absolute_width` and those after it). The old walk ends a run before an
  absolutely positioned child; the measure and layout do not. The break goes with the walk, in PR 3b:
  with a positive indent and a decorated empty inline box before such a child, 40 becomes 50 (test
  `indent_empty_box_before_out_of_flow_current_auto_width`, PM 4522).

## §9. Cost

"Once" in this memo counts recursive measures of a box. Reads of a child's style are not counted:
`participating_children` and the classification each read it.

The counts are the plan review's and §7.2's, derived and not run, each with its condition. d is the
nesting depth; the numbers are for d = 12.

| Tree | Count | Condition |
|---|---|---|
| Auto-width `inline-block`s nested d deep in one writing mode (case 17) | One measure of the outermost: d inline measures. One layout: d(d+1)/2 = 78, since layout fits every level | No scroll container, float or orthogonal box on the way. Before PR 1 an atomic ends the measure's recursion; block children already cost this today |
| The same with `overflow: hidden` on every level | d(d+1)(d+5)/6 = 442 | `dispatch_layout_child` lays a scroll container out twice, the first time with `measuring`, and a pass that has it does not branch again; so level i can be fitted i + 1 times, not 2^i |
| Auto-width floats nested as blocks | Quadratic in d | `layout_float` asks `max_content_width` at each level, which walks the rest of the chain. PR 3 |
| The mixed chain of case 24 | 1 measure of the innermost box per measure of the outermost | Each child is measured once (§7.1(d)); measuring an `inline-block` as a child and as an atomic would double per level |
| The alternating chain of §7.2 | 2^d layouts of the innermost box, on main and after PR 1 | PR 1 adds no probe (§7.2); PR 4 lowers it (§8) |
| A table nested d deep | 4^d cell layouts today (measured, PM records, handoff/layout/nest-measure-978424cb.md; 3^d for flex) | Tables and grid lay each cell or item out twice for its widths, once for its height and once to place it, flex once for its width; PR 2, PR 4 and PR 5 replace the width layouts by one measure each |

What keeps it bounded:

1. The measure lays out only an orthogonal child, and only where main's measure does (§7.2). PR 1 adds
   no layout call. A unit that adds a way into a probe shows that nothing the probe wrote outlives the
   final layout (§7.2, case 31).
2. The depth limit, as today.
3. A count test per PR, in the crate that holds the counter (§7.7; cases 17, 24, 31 and 33 for PR 1;
   nested tables at depth 4 for PR 2, where the count must fall against main). A counter is a
   `#[cfg(test)]` thread-local, as `SOLVE_COUNT` in block/replaced.rs.
4. Contributions are not kept between calls now, and no unit of this plan builds a kept value. If a
   count test shows growth beyond the stated bound, the shape is recorded in
   `#11-kept-layout-result-shapes-above-constant`; keeping each box's two contributions as a component
   on the entity (§10.1 D5) is opened by the PM on the measurement of the layout umbrella (§8.2 there).
5. After "a probe does not place" (docs/plans/2026-12-layout-reuse-within-pass.md, units K2; PM 2768) a
   container at formatter depth j has j + 1 content layouts, and each measures its items once, so a box at
   depth k is measured k(k+1)/2 times per pass: 36 at depth 8, 136 at depth 16 (derived there, §1). Each of
   PR 5, PR 4 and PR 2 states how many measures its container's layout makes per item, and its count test
   records them.

## §10. Decisions

The D-numbers are this memo's own; none is reused.

### §10.1 Decided

| # | Decision | Decided | Source |
|---|---|---|---|
| D1 | Where the measure chooses a formatting context, and how elidex-layout-block reaches the table, flex and grid measures | In the orchestrator crate, beside layout's choice. One classification that layout and the measure both match in full; one value handed down that holds the layout entry and one measure entry, the content sizes, called under the box rule (PM 2772); the plugin-trait receiver is `#11-layout-model-trait-has-no-measure` (Layout, 2027-02-28). It is a PR of its own after PR 1, with no change of behaviour (§5.2) | Architect's review of fe3f7164, conditions 1 and 2; PM 2107 |
| D2 | Whether PR 1 carries the box rule (row B) | Yes, one PR, the box rule as its first commit. Without it PR 1 counts a sized image at its natural size, more than layout places | PM 2104 |
| D3 | Order of PR 1 and the line-box memo's min-content prerequisite PR; the fate of `#11-inline-atomic-intrinsic-contribution` | PR 1 first. PR 1 closes that slot as the same defect as row 10. The line-box memo's order text is corrected in that memo, on the same branch (§6.3) | PM 2104 |
| D4 | Whether PR 1 fires the trigger of `#11-button-layout` ("the next change to replaced sizing"; asked of the earlier button slot, which PM 2712 closed into this one) | Not triggered, for PR 1 as it stood then: it read `replaced_size` and the two `resolve_replaced_*` functions and changed none of them. The change to how layout clamps a replaced box, PR 0's, was asked again as D23. `#11-button-layout` is the one slot for button layout; it also carries the old slot's defect in the Flex and Grid walk of positioned descendants | PM 2104; the slot, PM 2710, 2712 |
| D5 | Keeping contributions for a layout pass | Not now. If the count tests of §9 show a need: a component on the entity, not a table beside the tree. It waits for BX-2b and BF-2, since until then layout writes styles and tree during a pass and fixup runs after the first measure, so a kept value can go stale within the pass. Its invalidation is not a pass number of layout's own. **Corrected by PM 2752:** this row said "invalidated by the existing rendering-input version". That version is a contract row (the PM's dependency-order.md, §4, X32) and not code: at 978424cb5 only its tree part exists, `EcsDom::inclusive_descendants_version` (tree, text, attribute and slot changes), and no style version does (`git grep -n -i 'style_version\|style_generation'` under crates/ gives 0 hits; the control `git grep -n inclusive_descendants_version` gives hits). So: a value confined to one layout pass needs no version; it relies on layout writing no render input (no style, no tree) during the pass, and it is removed when the pass ends. A value that crosses passes needs the version, including a style part that does not exist yet. Both forms, and what enforces "layout writes no render input", are in docs/plans/2026-12-layout-reuse-within-pass.md (§8.1, §9.4; for crossing passes its draft 2, 662f785d2, §5.9). **Corrected by PM 2767:** "it waits for BX-2b and BF-2" is too short. Table fixup inside layout still writes the tree below a table one of whose parts is a slot, until BX-4. So a pass in which the fixup walk left out any table keeps nothing; values in ordinary tables are kept after BX-2b, or before it only on the showing that umbrella's §8.1 names; tables with a slot among their parts after BX-4. If the measurement of that umbrella's §8.2 shows measuring to be the cost, this kept contribution is built before the kept layout result (PM 2775). A kept value answers one question, and the version does not tell two apart (axis, constraint, percentage reference, subgrid tracks, depth left, the "no probe" mark): either only content sizes are kept, or the key names the rest. It gets a BX-0 census row and a place in BX-1's closed set | Architect's review, condition 4; PM 2107 |
| D6 | `white-space: nowrap` is not read by line breaking | `#11-white-space-nowrap-ignored-by-line-breaking`, closed by a PR of its own after PR 1. Layout and the measure change in one PR (§6.3, §7.3) | PM 2104 |
| D7 | What the anonymous item for direct text is (rows 8, F1) | A layout result with a size, an origin and a baseline, held in the item list during layout. No DOM node, no entity, no stored `LayoutBox`; its lines are the `InlineFlow` on the run's first text node. One grouping rule shared by the two collectors, the flex measure and the painter (§6.4). BX-2c is not needed | PM 2152; it replaces the box-relation form of PM 2107 |
| D8 | Flex container sizes: CSS Flexbox 1 §9.9.1.1 or §9.9.1.2 | §9.9.1.1 in core. §9.9.1.2 is not built now; if it is needed it is compat, behind the flex plugin's gate. The G3 line and the tests are in §8 | Architect's review, condition 5; PM 2107 |
| D10 | PR 2's predecessors | `layout-table-track-boxes`, then BF-2, then BF-3, then PR 2; L1's positioning PR and the entry PR before PR 2 | PM 2104, 2107 |
| D11 | Ledger: rows B and F1 had no slot; `#11-auto-width-table-fills-container` was not found in the ledger file by name | Done by the PM | PM 2104 |
| D14 | When the text-item PR goes, and what PR 5 does about direct text until then | It does not wait for PR 5 or for BX-2c. It comes after inline images II-1 and L1's first font PR; where it stands to PR 5 and PR 4 is by cost, and this memo recommends before both (§6.4). Slot `#11-direct-text-in-flex-and-grid-not-an-item`, owner Layout, 2027-01-10. No unit stops the flex measure counting direct text. A `display: none` element between two text nodes splits them into two items; a comment does not (CSS Display 3 §1) | PM 2152, 2159 |
| D15 | A multi-column container is measured as a block container, while layout sends it to `layout_multicol` (§4, §5.2) | Slot `#11-multicol-intrinsic-size-as-block`, owner: Layout (PM 2773), 2027-02-28. The right value is checked against the specification when the slot is taken. The entry PR keeps today's value and names the slot at the arm | PM 2152 |
| D16 | When the entry PR lands | After L1's positioning PR and L1's first font PR, before II-2. The lane tells the PM a day ahead; it changes the `layout_child` parameter everywhere (§6.2) | PM 2152 |
| D17 | From inline images until PR 3, a float or an absolutely positioned box that holds only an image has content width 0, and the image overflows it (§7.1(d)) | No second route in PR 1. PR 3 may come directly after the entry PR if the units before it in §1 cannot go yet | PM 2152, 2159 |
| D18 | The split of inline images into II-0, II-1 and II-2, and where II-2 goes | As proposed: II-0 (`#11-inline-level-box-fills-the-line`), II-1, L1's first font PR, II-2, the nowrap fix, then PR 1. D21 replaces this order where the two differ | PM 2113 |
| D19 | The order of the units after the entry PR | PR 1, the entry PR, PR 5, PR 4, PR 2, PR 3. Auto-width flex items at 502px are the worst layout defect known on ordinary pages. PR 1 is kept to what PR 5 needs (§7.1) | PM 2159 |
| D20 | What the entry returns (plan review, IMP 5, 8, 9) | Two questions, content sizes and contribution, over one record of the box's own sizing; callers with a rule of their own combine from the record; no second measure and no probe (§5.1) | PM 2152 |
| D13 | L1's positioning follow-ups: which functions, and where PR 3 stands to them | PR 3 goes before the first of the five slots that touches the same function, and PR 3's plan says which one it expects to meet. The slots and their functions are in §6.2. L1's positioning PR, open as #1062 when this was decided, has landed (63bbaa48d) | PM |
| D21 | D16, D18 and D19 could not all hold | The order is II-1, L1's first font PR, PR 0, PR 1, the entry PR, then II-2 and PR 5. PR 0 needs neither II-1 nor the font PR and may go at any time. The PM gets a day's notice before the entry PR | PM |
| D22 | PR 5 and PR 4 come before the table work; an item that holds a table part with no table round it was measured before fixup (§6.1) | BF-2 before PR 5. If BF-2 would hold flex up by more than a few days, the lane tells the PM: PR 5 may then go first with that one case as a known gap. BF-2 landed first (#1156, 7ab7fc96f), so the gap does not arise | PM |
| D23 | Does removing the `replaced` exception from layout's clamp fire the trigger of `#11-button-layout` (asked of the earlier button slot, closed into it by PM 2712)? | Not fired. The PR's description names the corrected case; the PR was PR 0 (#1077) | PM |
| D24 | Orthogonal atomic inlines go to PR 4, with the block-extent question | Yes | PM |
| D25 | A percentage `height` on a replaced box was not resolved by layout (§4) | Slot `#11-replaced-percentage-height-ignored` (Layout, 2027-01-31); layout and the measure were to change together. They did not: layout's half landed in #1131 (0e53d38cb), and the measure's half is PR 1's, which closes the slot (D33) | PM; restated by PM 2712 |
| D26 | Plan review of 68d964b4, IMP 1: both axes of a replaced box under a limit on the other axis and under `box-sizing` | Split off as PR 0, replaced box sizing, with the removal of the `replaced` exception from `AxisSizing`'s `constrained`. One solver for both axes by CSS2 §10.4's table, used by layout and the measure. One code gate, no plan review of its own. PR 1 sits on it (§6.5). Landed as #1077 (b62a5e9c1) | PM, on that review |
| D27 | The same review, CRIT 1: through the atomic term a measure re-enters the probe of an orthogonal block | Gone in PR 1 by design, not by a depth limit. Handing the measured value to the probe was preferred and is not sound: it leaves every fit below the first to measure again, and needs a value kept per box (§7.2). So the measure enters a probe exactly where main's does: on every path the atomic term adds, an orthogonal box counts zero, as main's atomic does, with the gap named and a count test | PM, on that review; the choice between the two is this memo's, by reading |
| D28 | The same review, IMP 2, 3, 4 | Floats side by side: as on main in PR 1, with a control; a named constraint of PR 3. Edges of an inline box: no value falls; the item list cannot carry them before the line-box memo's PR-1b, so PR 1 keeps main's value for the one case main has it and names it. One rule for forced breaks and one for no-wrap (§7.1(c)); the line feed and `br` PR lands before PR 1 | PM, on that review |
| D29 | The same review, IMP 5, 6, 7 and MIN 1 to 4 | Grid asks for content sizes only when `GridItemSizing` uses them; `collect_grid_items` classifies on a local copy of the style. The inline measure is a function over collected items with an atomic-resolving closure. Count tests live in the crate that holds the counter. Compressible controls are listed one by one; `text-indent` is out of scope; cost claims are the review's counts with their conditions | PM, on that review |
| D33 | The percentage reference of a replaced box in the measure. Since #1131 layout resolves a percentage `height` on a replaced box against a definite containing block, while `explicit_intrinsic` passes none, so the two differ (case 25) | The measure passes the reference, as layout does since #1131, so that layout and the measure agree (invariant A). CSS Sizing 3 §5.2.1 treats specially only "a percentage value that resolves against a size in the same axis as the intrinsic size contribution"; a percentage on the other axis resolves as usual. PR 1 carries it, not the entry PR: the entry PR changes no behaviour (D1, §5.2), and PR 1 creates `content_sizes` and `intrinsic_contribution`, which the reference travels through (§7.1(b)), so it is one parameter of functions PR 1 creates. The entry PR's measure value takes the same parameter. PR 1 closes `#11-replaced-percentage-height-ignored` (D25) | PM 2712 |
| D34 | Where the compressible-replaced predicate of §7.1(a) lives | In elidex-layout-block's helpers.rs, beside `control_box` and `is_atomic_inline_element`: one place for how layout treats a control (One issue, one way). Not in elidex-form. It yields to IBP-classify's answer when that lands | PM 2712 |
| D35 | How the measure asks the solver for one axis as if its preferred size were auto and it had no limits (§7.1(a), §7.8) | An explicit parameter of `used_replaced_size` (block/replaced.rs) that names that axis; layout's callers pass none. Not a copy of `ComputedStyle` with the axis edited: a copied style is a forged value that could reach other readers | PM 2712 |
| D36 | Whether the three other places in layout that build "specified then constrained" by hand move to `AxisSizing::definite_content_size` with `child_containing_block`: `resolved_height` (elidex-layout-flex lib.rs), `definite_height` (elidex-layout-multicol lib.rs, `limits` then `clamp_min_max`), and the float's width in `layout_float` (block/children/helpers.rs) | Yes, in PR 1 (§5.3, §7.1(b)): one function derives a box's size where its own style makes it definite (One issue, one way). The move is behaviour-preserving, with the same reference and padding plus border at each site. Tests on main pin each site's value (named in §7.1(b)), and §7.7 case 39 guards the part none pins, the clamp by the box's own limits at the flex and float sites | PM 2713 |

### §10.2 Open

| # | Decision | For | Recommendation | Decided by |
|---|---|---|---|---|
| D9 | Rows 3 and 4: are the content heights right on main? | driver | Measure before PR 4's plan (needs a cargo slot), with the available height and the percentage reference told apart. A row that turns out to need a text item moves to the text-item PR | Measurement |
| D12 | Replaced boxes without a natural size (CSS Sizing 3 §5.1: 300×150, or the aspect-ratio rules) | driver | Not in PR 0 or PR 1: `replaced_size` gives every replaced box a size today, and which boxes lack one is IBP-classify's | Scope; the IBP program owns replaced-ness |
| D30 | Which unit lifts PR 1's zero for an orthogonal box below an atomic (§7.2). The PM named the entry PR for the case that the lift needs that PR's value | PM | PR 4, by the block-extent question. The entry PR changes no behaviour (D1). A value kept per box is not PR 4's: it is K0/K1 of the layout umbrella or the kept contribution of D5, which the PM opens, under the waiting condition of that umbrella's §8.1 (not "after BX-2b and BF-2") | D1, D5, D24 |
| D31 | On main the alternating chain of §7.2 already lays its innermost box out 2ⁿ times for n levels, and more where each level also has a block-level child, since main's loop then measures the atomic as well (derived, not run). PR 1 leaves both counts as they are | PM | Register a slot, owner Layout, with PR 4 as the unit that closes it, and run case 31(b) on main first to confirm the count | Found by reading for this revision |
| D32 | For an atomic that is a direct child of a box with a block-level child, PR 1 keeps main's full measure with its probes (§7.1(d)). The other way is the "no probe" mark for every atomic: one rule and fewer probes than main, but the value of an orthogonal box in such an atomic falls to zero | PM | Keep main's measure, as for the inline-box edges (D28): no value falls, and PR 4 removes the distinction | No regression against one rule |

## §11. What was checked

For this revision the functions each finding rests on were read at 68d964b4c (which holds the planning
base), and inline/measure.rs, inline/collect.rs and inline/pack/items.rs on branch
`layout-run-end-line-feed` at 85e219f10. At that planning base a search for `text_indent` under crates/ found nothing (the
same search finds `white_space`). CSS2 §10.3.2, §10.3.5, §10.4, §10.6.2 and CSS Sizing 3 §5.1, §5.2.1,
§5.2.2 are from `.claude/tools/webref body`. The per-finding records, with the functions read, are
handoff/layout/umbrella-rev-68d964b4-disposition.md and, for the review before it,
umbrella-rev-eec64d7c-disposition.md. The facts of the first brief were checked at 043d3d59e and are in
§1 and §4.

The revision for main dabc0feb6 (PM 2712) rests on the comparison handoff/layout/width-plan-vs-main.md
(18 findings) and on these, read at dabc0feb6 for it: block/replaced.rs (`used_replaced_size`),
block/sizing.rs (`AxisSizing`, `resolve` of `GridItemSizing`), intrinsic/mod.rs (`explicit_intrinsic`,
`intrinsic_on_parent_axis`, `inner_intrinsic_sizes`), helpers.rs (`ControlBox`, `control_box`,
`with_replaced_content`, `is_replaced`, `is_atomic_inline_element`, `replaced_size`), inline/collect.rs
(`inline_child`), inline/measure.rs, inline/atomic.rs (`containing_block_size`), lib.rs (`LayoutEnv`), the
grid item sizing in elidex-layout-grid/src/position.rs, the form-control rules of elidex-style/src/ua.rs,
the test names of block/tests/height_replaced.rs, and the callers of `used_replaced_size` (block/mod.rs,
block/children/stack.rs, positioned/layout.rs, intrinsic/mod.rs) and `intrinsic_on_parent_axis`. CSS Sizing 3 §5.2.1 was looked up again with `.claude/tools/webref body
css-sizing-3 cyclic-percentage-contribution`. The landed shas are from `git log`.

Not done: no test was run and no value was measured for this memo; every count and every "before" value
is derived, and §7.8 runs them. Rows 3 and 4 are unmeasured on main. Not read: table text, L1's
positioning code and its follow-ups, float.rs, the render-constructs memo, dependency-order.md, and the
slot ledger's text of `#11-button-layout`. The entry PR, PR 2 to PR 5 and the text-item PR have outlines,
not plans.
