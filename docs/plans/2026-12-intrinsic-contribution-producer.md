# One producer of min-content and max-content contributions

Layout · PM 2074, 2103, 2104, 2107, 2113, 2152, 2159 · slot `#11-intrinsic-contribution-producer` (with
`#11-auto-width-table-fills-container`, `#11-inline-atomic-intrinsic-contribution`,
`#11-direct-text-in-flex-and-grid-not-an-item`) · planning base 043d3d59e · umbrella plan, with PR 1 in
detail (§7)

Words used here are the specifications': *min-content contribution*, *max-content contribution*, *outer size*,
*atomic inline*, *shrink-to-fit*. "The measure" means the code that returns the sizes of a box (§5.1).
"Read" marks a fact taken from the source at the planning base. "Measured" marks a number someone ran; its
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

The program is seven units. PR 1 to PR 5 keep the numbers of PM 2074, so earlier records that say "PR 2"
still mean the tables. The two other units have names, not numbers: **the entry PR** and **the text-item
PR**. No other name is used for a unit in this memo.

| Order | Unit | Rows (§4) |
|---|---|---|
| 1 | **PR 1**: the box rule, the two questions, and atomic inlines in the inline measure | 10, B |
| 2 | **The entry PR**: the measure entry handed down beside the layout entry; no change of behaviour (§5.2) | none |
| 3 | **PR 5**: flex | 7, F |
| 4 | **PR 4**: grid, and orthogonal atomic inlines (§7.5) | 1, 2, 5, G, 3/4 |
| 5 | **PR 2**: tables | 6, 11, T, T2 |
| 6 | **PR 3**: floats and absolutely positioned boxes | 9 |
| beside | **The text-item PR**: direct text in a grid or flex container (§6.4) | 8, F1 |

Inside the program, PR 1 comes first and the entry PR second. The order 5 → 4 → 2 → 3 is by what pages
show (§10.1 D19): auto-width flex items at 502px are the worst layout defect known on ordinary pages. PR 3
may go directly after the entry PR if the units before it cannot go yet (§10.1 D17). The text-item PR is
not in the chain: it comes after inline images II-1 and L1's first font PR, and this memo recommends it
before PR 5 (§6.4). Each unit starts when its predecessors outside the program are in (§6.1). Each unit
gets its own plan and its own `/elidex-plan-review` before code, except PR 1, whose plan is §7 of this memo.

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
- **F — Cost.** The measure does not run layout, except for the block extent of an orthogonal child. One
  measure of a box measures each box under it once, and the work per layout pass is bounded (§9).

| Pair | Required intersection |
|---|---|
| A × B | A box that layout sizes from a property (an image with `width: 20px`) contributes that size, not its content or natural size. A box layout does not place contributes nothing, whatever its properties. |
| A × C | The child list is the flat tree with `contents` elements replaced by their children, read the same way on both axes. An orthogonal child is still one box of the list. |
| A × D | The measure reads the item list layout packs (`collect_inline_items`), so a break opportunity exists in the measure exactly where an item boundary exists in layout. An atomic is one item in both. A run ends at a block-level child in both; sizes add inside a run, and between runs and blocks the largest wins (§7.1(d)). |
| A × E | The box whose width is fitted is the box that is then laid out. Fixup that changes the child list (CSS Tables 3 §2.2.1) runs before the measure, or the first layout and the second differ (`#11-intrinsic-measured-before-table-fixup`). |
| A × F | Counting the same boxes must not need a layout of them. Where the list depends on layout state (fixup, blockified styles), that state is settled before measuring, not by measuring. |
| B × C | Sizing properties are physical (`width`, `height`). The rule picks the pair on the asking axis; for an orthogonal child the block extent comes from a layout at the inline size layout will give it (§7.5). |
| B × D | A box's min-content contribution is floored by its own minimum size and capped by its maximum size in that axis; breaking inside it cannot go below the floor. |
| B × E | The fit of an auto-width box uses the content sizes (§5.1), then the box's min and max sizes clamp the result. Edges are added once, by the box rule, not again by the caller. |
| C × D | Break opportunities are taken along the inline axis of the inline formatting context that holds the text, also when that context is vertical. |
| C × E | The available size in a fit is on the fitted box's own inline axis. In a vertical box this is the available height. |
| D × E | When the available size is below min-content the fitted box overflows its container rather than breaking further. Only a measure with a min-content gives this floor. |
| B × F | The box rule reads styles and natural sizes only. It never lays out to learn a size a property already states. |
| C × F | The orthogonal case is the one place the measure calls layout. It is one probe per orthogonal child, with `is_probe` set and fed the inline size already measured, so that the probe does not measure again (§7.5). It counts in §9's bound, and nothing it writes outlives the final layout (§9). |
| D × F | Text is measured once per item for max-content and once per unbreakable segment for min-content; both come from one pass over the item list. |
| E × F | A fit asks for the two contributions of one box once. It does not ask per available width. |

## §3. Spec coverage map

Section numbers and titles are from `.claude/tools/webref heading` and `coverage-map`; quoted prose is from
`.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS SIZING 3 §2.1 Auto Box Sizes | min-content, max-content and fit-content inline size | definite available size; min-content constraint; otherwise | `shrink_to_fit_width` (intrinsic/mod.rs), `fit_inline_content` | ✓ | yes |
| CSS SIZING 3 §2.2 Intrinsic Size Contributions | outer size; auto margins zero; max floored by min | all | box rule in `compute_intrinsic_sizes`; `with_inline_margins` | ✓ | yes |
| CSS SIZING 3 §5.1 Intrinsic Sizes | sizes of a float in a zero or infinite containing block; replaced boxes without natural size | natural size present (PR 1); absent (not taken, §10.2 D12) | `explicit_intrinsic` | ✗ | yes |
| CSS SIZING 3 §5.2 Intrinsic Contributions | contribution of a box | all | `intrinsic_on_parent_axis` | ✓ | yes |
| CSS SIZING 3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes | rules 1 to 4, with rule 3's floor from the other axis through the ratio | replaced / non-replaced × min / max × preferred, max, min size, margin, padding | box rule (PR 1) | ✓ | yes |
| CSS SIZING 3 §5.2.2 Compressible Replaced Elements | which form controls count as replaced for rule 3 | `input` of a type that is not button-like, `select`, `textarea`; not `button`. `progress`, `meter` and `marquee` have no control state and are not taken | the predicate of §7.1(a) (PR 1); IBP-classify's answer when it lands | ✗ | yes |
| CSS SIZING 3 §3.3 Box Edges for Sizing: the box-sizing property | which box a stated size measures | `content-box`; `border-box`, for the preferred, minimum and maximum size, replaced or not | `OwnSizing`; `AxisSizing`'s `constrained` (PR 1) | ✓ | yes |
| CSS2 §10.3.5 Floating, non-replaced elements | shrink-to-fit width | auto width | `layout_float` (PR 3) | ✓ | yes |
| CSS2 §10.3.7 Absolutely positioned, non-replaced elements | cases 1 and 3, shrink-to-fit | auto width with one or both insets auto | `layout_absolutely_positioned` (PR 3) | ✗ | yes |
| CSS2 §10.3.9 inline-block, non-replaced elements in normal flow | shrink-to-fit as for floats | auto width | `shrink_to_fit_input` | ✓ | yes |
| CSS2 §10.3.3 Block-level, non-replaced elements in normal flow | both margins auto: centre | table with a used width (PR 2) | `apply_margin_auto_centering` | ✗ | yes |
| CSS2 §10.4 Minimum and maximum widths: min-width and max-width | clamp | row 5, vertical grid (PR 4) | `layout_grid` | ✗ | yes |
| CSS TEXT 3 §5.5 Line Breaking Details | opportunity before and after an atomic inline; none at inline box boundaries or out-of-flow boxes | atomic; placeholder; the GL / WJ / ZWJ exception (not in layout, §7.3) | `inline/measure.rs` (PR 1) | ✗ | yes |
| CSS TEXT 3 §4.1.1 Phase I: Collapsing and Transformation | collapse across items; a space after an atomic is kept | all | `collapse_inline_whitespace` (read, unchanged) | ✓ | yes |
| CSS TEXT 3 §4.1.2 Phase II: Trimming and Positioning | trailing space at a line end | not taken: the line-box memo's min-content prerequisite PR owns it (§6.3) | — | ✗ | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | `none` generates no box; `contents` is replaced by its contents | both | `participating_children`, `collect_inline_items` | ✓ | yes |
| CSS DISPLAY 3 §A Glossary | *atomic inline*: an inline-level box that is replaced, or that establishes a new formatting context | both; the replaced branch enters the item list with inline images, before PR 1 (§6.3) | `collect_inline_items_inner` (read by PR 1, not changed) | ✓ | yes |
| CSS WRITING MODES 4 §7.3 Orthogonal Flows | block extent of an orthogonal child | same or orthogonal; an orthogonal atomic is PR 4's (§7.5) | `intrinsic_on_parent_axis` | ✗ | yes |
| CSS WRITING MODES 4 §7.3.1 Available Space in Orthogonal Flows | the inline size an orthogonal child is laid out at | PR 4 (§7.5) | `intrinsic_on_parent_axis` | ✗ | yes |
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

The breadth is that of the whole program. PR 1 touches the seven CSS Sizing 3 rows, the two CSS Text 3 §5.5 and
§4.1.1 rows and CSS Display 3 §2.5. The CSS Display 3 §A row is the inline-images
work's; PR 1 only reads its result. The entry PR touches no row: it changes no behaviour.
The preflight's split verdict is met by the split into seven units (§1). PR 1 alone is ten rows over three
specifications; its two parts (the box rule and the inline term) are kept in one PR for the reason of
§10.1 D2.

## §4. All rows

"Row" numbers are the slot's (the Where table of `#11-intrinsic-contribution-producer`, PM 1156). Rows T,
F1 and B are not in that table: T is `#11-auto-width-table-fills-container`; F1 and B were found by reading
for this memo. The PR column uses the unit names of §1. Paths are under crates/layout/. Measured values are from
handoff/codex-lanes/l1/classify-3fb1140d.md (head 3fb1140d, or bcd12247 for row 11) unless another source is named.

| Row | Defect | Caller | Today | Right value and rule | PR |
|---|---|---|---|---|---|
| 10 | An atomic inline counts as zero in both contributions | `compute_block_intrinsic` → `min_content_inline_size`, `max_content_inline_size` (elidex-layout-block/src/inline/measure.rs) | A grid item whose only child is a 40px `inline-block`: used width 0 (measured) | 40. CSS Sizing 3 §2.2: contributions are "based on the outer size of the box" | 1 |
| B | The box rule ignores the box's own properties: a replaced box always contributes its natural size, and `min-width` / `max-width` are never applied | `explicit_intrinsic` (elidex-layout-block/src/intrinsic/mod.rs) | A 60px-wide image with `width: 20px` contributes 60; a box with `min-width: 100px` contributes its content (read) | 20; 100. CSS2 §10.3.2 by way of `resolve_replaced_width`; CSS Sizing 3 §5.2.1 note: "also floored by the minimum size in its own axis" | 1 |
| 6 | White space in a row counts as a column | `compute_table_intrinsic` (elidex-layout-block/src/intrinsic/table.rs) | 30px cell, spacing 8: 30/30 without leading white space, 38/38 with (measured) | The same value both ways (46 once row 11 is fixed; derived). CSS Tables 3 §2.2.1. The unlanded branch `layout-table-track-boxes` already filters these children here (read at 704a6e676) | 2 |
| 11 | The two outer spacing edges are missing | `compute_table_intrinsic` | 60px cell, spacing 10: 60/60 (measured, bcd12247) | 80/80. CSS Tables 3 §3.8.2: spacing "times one plus the number of columns" | 2 |
| T | An auto-width table fills its containing block; columns share space without regard to content; `margin: auto` does not centre it | `layout_table` → `resolve_content_width`, `compute_column_widths` (elidex-layout-table/src/helpers.rs) | Columns "one"/"three" and "two"/"four": 501 and 501 (measured at cf5475122, handoff/layout/auto-width-table-scope.md) | max(min(GRIDMAX, containing block width), used min-width), CSS Tables 3 §3.9.1; centring, §3.1 and CSS2 §10.3.3 | 2 |
| T2 | `compute_table_intrinsic` is a second column measure: no `rowspan`, no `col` widths, no captions, a spanning cell split equally | `compute_table_intrinsic` | (read) | One measure, CSS Tables 3 §3.8.3 | 2 |
| 9 | Floats and absolutely positioned boxes use a second walk with no min-content; it reads physical `width` in every writing mode and knows nothing of flex, grid or table content | `layout_float`; `layout_absolutely_positioned` → `shrink_to_fit_width` (elidex-layout-block/src/positioned/constraints.rs) → `max_content_width` | An empty grid with tracks, floated or absolutely positioned: 0×43 (measured). Fit is min(preferred, available) (read) | 57×43; min(max(min-content, available), max-content), CSS2 §10.3.5 and §10.3.7 | 3 |
| 8 | Direct text in a grid container is not an item | `collect_grid_items` (elidex-layout-grid/src/helpers.rs) | "Hello": 0/0; the block control gives 35.546875 (measured). In a 300×100 grid centred both ways the text is painted at x 0, baseline 14.3 (measured at a5b82ee75) | An anonymous grid item of the text's size, placed as an item. CSS Grid 2 §6 (§6.4) | text-item |
| 1 | Tracks named only by `grid-template-areas` are not counted | `compute_grid_intrinsic` (elidex-layout-grid/src/helpers.rs), `layout_grid` (elidex-layout-grid/src/lib.rs) | Nested empty grid with two areas: 0×0 (measured) | 57×43. CSS Grid 2 §7.1 | 4 |
| 2 | An empty `fr` track is unbounded as soon as another track holds an item | `compute_grid_intrinsic` | 30px + 7px gap + empty 1fr: width 100, contributions 37/∞ (measured) | 37, 37/37. CSS Grid 2 §12.7, indefinite free space | 4 |
| 5 | A vertical grid's used width escapes `min-width` / `max-width` | `layout_grid` | 43×57, 43×57, 90×57 (measured) | 80×57, 25×57, 25×57. CSS2 §10.4. Not a measure defect; it is in the slot and in the same function | 4 |
| G | Grid track sizing measures items by two layouts, at 1px and at the container width | `measure_item_content` (elidex-layout-grid/src/helpers.rs) | An auto-width block item reports the probe width as its max-content (read). With `grid-auto-flow: column; justify-content: start` each auto column is 1024px in a 1024px viewport (measured at a5b82ee75) | The item's minimum, min-content and max-content contributions, from the content sizes and `OwnSizing`. CSS Grid 2 §12.5, §6.6 (§8) | 4 |
| 7 | In a vertical flex container the row gap and column gap are exchanged at placement | `layout_flex` (elidex-layout-flex/src/lib.rs) | Two 20px items: 19 / 7 (measured) | 7 / 19. CSS Gaps 1 §2.1. Not a measure defect; in the slot | 5 |
| F1 | Direct text in a flex container is no item: layout gives it no size and no place, the painter draws it at the container's content start, and the measure counts it | `collect_flex_items` (elidex-layout-flex/src/helpers.rs) skips a child without a style; `collect_child_intrinsic_sizes` counts it; `emit_inline_run` (crates/core/elidex-render/src/builder/inline.rs) paints it by its fallback | In a 300×100 `flex` centred both ways the text is at x 0, baseline 14.3. An `inline-flex` link with 4px padding that holds only text is 36.2 wide and 8 high, the padding only (measured at a5b82ee75, handoff/layout/direct-text-items.md) | An anonymous flex item, CSS Flexbox 1 §4 (§6.4) | text-item |
| F | Flex measures items by layout: base size at 1e6 or the container width, automatic minimum at 1px | `collect_flex_items`, `compute_automatic_minimum` | Two auto-width links in a row with `gap: 20px`: 502px each in a 1024px viewport (measured at a5b82ee75) | Each link at its text's width. Base size, automatic minimum and contribution each from the content sizes and `OwnSizing`. CSS Flexbox 1 §9.2, §4.5, §9.9.3 (§8) | 5 |
| 3, 4 | Content heights of a vertical grid differed from the expected values on both commits compared | `layout_grid` | Finding 4's height became 57 at the fix (handoff/codex-lanes/l1/pr-ga-pm1156-sites.md). The state on main is not measured | Re-measure before PR 4's plan (§10.2 D9) | 4 |

Four further defects that the rows meet but this program does not own:

- **A replaced element with `display: inline` gets no inline layout.** `is_atomic_inline`
  (elidex-layout-block/src/inline/collect.rs) tests four display values only. An `<img>` has no UA `display`
  rule, so it computes to `inline`; `collect_inline_items_inner` treats it as an inline element, recurses into
  its (no) children and emits no item. It gets no box and no place on the line (read). The same holds for an
  `<iframe>`: crates/css/elidex-style/src/ua.rs has a `display: inline-block` rule for `input`, `textarea`,
  `select` and `button` only (read), so an `<iframe>` computes to `inline` too. Only those four form controls
  are atomic by UA rule today. This is `#11-replaced-inline-no-atomic-layout`; the inline-images work closes
  it for elements that have their replaced component, before PR 1 (PM 2104; §6.1, §6.3).
- **`white-space: nowrap` is not read by line breaking.** No file under elidex-layout-block/src/inline/ or
  crates/text/ names the `NoWrap` variant (read; the same search finds it in elidex-plugin). The slot is
  `#11-white-space-nowrap-ignored-by-line-breaking` (Layout, 2027-01-15; §10.1 D6).
- **A multi-column container is measured as a block container.** Layout sends a box with `column-count` or
  `column-width` to `layout_multicol` (the `is_multicol` arm of `dispatch_inner`); the measure's `match` in
  `compute_intrinsic_sizes` has no such arm and takes the block measure (read). Whether the value is wrong
  was not checked against a specification for this memo. The entry PR makes the difference visible and
  keeps it (§5.2). Slot `#11-multicol-intrinsic-size-as-block` (owner: PM, 2027-02-28; §10.1 D15).
- **A percentage `height` on a replaced box is not resolved.** `resolve_replaced_width` and
  `resolve_replaced_height` take any `height` that is not a length as auto, and `resolve_block_height`
  skips the preferred size of a replaced box (read). An image of natural size 60×30 with `height: 50%` in
  a block of `height: 40px` is placed 60 wide; 40 is right (derived). The measure calls the same
  functions and agrees with layout. No slot yet (§10.2 D25).

## §5. The one measure

### §5.1 Parts

1. **Two questions about a box.** Callers do not all need the same number. A table cell, a grid item and
   a flex item each need the content's sizes apart from the box's own `width`; a block child or an atomic
   inline needs only the contribution. So the entry answers two questions, both on the inline axis of the
   container that asks (invariant C):

   | Question | Returns | Has applied |
   |---|---|---|
   | **Content sizes** | The min-content and max-content sizes of the content box (CSS Sizing 3 §5.1): the box as if its preferred size on that axis were auto, with no minimum or maximum. For a box with children, the content measure of its formatting context (part 3). For a replaced box, its natural size, or the other axis's stated length through the ratio | Nothing of the box's own on that axis. No padding, border or margin |
   | **Contribution** | The outer min-content and max-content contributions (CSS Sizing 3 §5.2) | The box rule (part 2): preferred, minimum and maximum size, `box-sizing`, cyclic percentages, then padding, border and margins |

   Both are built from one record that is read from the style and walks nothing:

   ```rust
   /// A box's own sizing on one axis, as a contribution reads it. Every length is a content-box
   /// length: `box-sizing` is applied here, for every box, and nowhere else in the measure.
   pub struct OwnSizing {
       pub preferred: Stated,            // Auto | Length(f32) | Cyclic
       pub min: f32,                     // a percentage is zero (§5.2.1 rule 4)
       pub max: Stated,                  // Auto means none
       pub replaced: bool,               // `replaced_size` answers for the box
       pub compressible: bool,           // §5.2.1 rule 3 applies to it (§7.1(a))
       pub transferred_min: Option<f32>, // the other axis's minimum, through the ratio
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
   settles its shape (§8); PR 1 leaves the probe as it finds it.
2. **Box rule** (invariant B): `OwnSizing::contribution` (NEW). Preferred size if the property states one;
   otherwise the content sizes; then the maximum and the minimum; then padding, border and margins
   (§7.1(a)). It is the only place the measure applies a box's own properties.
3. **Content measure**, one per formatting context, chosen by the one classification of §5.2: block (runs
   and blocks, §7.1(d)), inline (the item list of one run), flex, grid, table.
4. **Fit.** `shrink_to_fit_width` in elidex-layout-block/src/intrinsic/mod.rs is the only shrink-to-fit
   function. `fit_inline_content` applies it with the box's edges and limits.

### §5.2 One classification and one value handed down (the entry PR; §10.1 D1)

Today (read):

- Layout chooses in `dispatch_inner` (crates/layout/elidex-layout/src/layout/mod.rs), a `match` on
  `style.display`: `contents` (no box), flex, grid, table, then a guard arm for a multi-column container
  (`is_multicol`), then block for everything else.
- The measure chooses in `compute_intrinsic_sizes` (elidex-layout-block/src/intrinsic/mod.rs), a second
  `match` on `style.display`: flex, grid, table, then block for everything else.
- The two differ for a multi-column container and for `contents`, and nothing makes them agree.
- elidex-layout-block cannot call the grid or table crates. Grid comes in as a function pointer
  (`GridIntrinsicFn`) that every function of the measure passes along, and the table and flex measures were
  written inside elidex-layout-block, apart from their layout code. PR 2 needs the table crate's cell grid
  (spans, `col` elements, collapsed borders) for the column measure, and PR 3 needs to reach the grid measure
  from `layout_float`, which has no such pointer.

The entry PR changes four things and no value:

1. **One classification.** One function in the orchestrator crate (crates/layout/elidex-layout) takes a
   box's computed style and says which formatting context the box makes. It returns an enum with one variant
   per kind: none (`contents`), block, multi-column, flex, grid, table. `dispatch_inner` and the measure both
   `match` on that enum, with every variant written out and no wildcard arm, so a new kind does not compile
   until layout and the measure each have an arm for it. No other code chooses a formatting context from
   `display`. Other questions asked of `display` are not this one and stay where they are: whether a box is
   inline-level and atomic (`is_atomic_inline`), and whether a container needs table wrappers
   (`ensure_table_wrappers`).
   The two differences of today become two arms of the measure that say so: the multi-column arm and the
   `contents` arm both call the block measure, as today. The entry PR does not correct them; the multi-column arm names slot
   `#11-multicol-intrinsic-size-as-block` (§10.1 D15).
2. **One value handed down.** Today `ChildLayoutFn` (elidex-layout-block/src/lib.rs) travels two ways: as
   a parameter of every layout function and as the field `layout_child` of `LayoutEnv`. The entry PR replaces
   the type by one `Copy` value that holds both entries, built in one place in the orchestrator:
   - the layout of a child, today's `dispatch_layout_child`:
     `fn(&mut EcsDom, Entity, &LayoutInput<'_>) -> LayoutOutcome`;
   - the measure of a box: the two questions of §5.1, content sizes and contribution, as the orchestrator's
     entry answers them (crates/layout/elidex-layout/src/intrinsic/mod.rs). Each is
     `fn(&mut EcsDom, Entity, &LayoutEnv<'_>) -> IntrinsicSizes`. `own_sizing` reads the style only and is
     called directly.

   Everything that took `ChildLayoutFn` takes that value. The measure entry is never a second argument.
   `GridIntrinsicFn` and its parameter on every function of the measure go, also on `intrinsic_contribution`
   and `content_sizes` (§7.1(b)). So do the two places that pass `compute_grid_intrinsic` by name:
   `shrink_to_fit_input` in the orchestrator and the item sizing in elidex-layout-grid/src/position.rs. `layout_block_only`, which tests in elidex-layout-block pass as `layout_child`, gets a matching
   value with a block-only measure. The names of the enum and of the value are the entry PR's plan's.
3. **Seats.** The orchestrator holds the classification, both `match`es and the value. elidex-layout-block
   keeps the box rule and the block and inline measures; the orchestrator's measure entry applies the box
   rule around its `match`. The grid measure (`compute_grid_intrinsic`) is called from the `match` directly.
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
| PR 1 | `min_content_inline_size` and `max_content_inline_size` as two passes (one function returns both, §7.1(c)); `explicit_intrinsic` (replaced by the box rule); `inner_intrinsic_sizes`; the `replaced` parameter of `AxisSizing`'s `constrained`; the pass in `compute_block_intrinsic` that hands every child to the inline measure after the child loop; the hand-written margin additions in `compute_block_intrinsic`, `collect_child_intrinsic_sizes` and `compute_grid_intrinsic` | `max_content_width` still walks for floats and absolutely positioned boxes, and passes "atomics count zero" to the inline measure, as today |
| Entry PR | `GridIntrinsicFn` and its parameter; `ChildLayoutFn` as a separate parameter and field; the `match` on `display` in `compute_intrinsic_sizes` of elidex-layout-block (§5.2) | The table and flex measures are still in elidex-layout-block |
| Text-item PR | The two places that skip a child without a style, in `collect_grid_items` and in `collect_flex_items`; the copy of the grouping rule in `collect_child_intrinsic_sizes`; the painter's own run collection and its fallback inside a flex or grid container (§6.4) | Element items are still probed |
| PR 5 | The probe layouts in `collect_flex_items` and `compute_automatic_minimum`; `collect_child_intrinsic_sizes` (the flex measure reads flex layout's item list); `compute_flex_intrinsic` leaves elidex-layout-block for the flex crate | Nothing for flex |
| PR 4 | The two probe layouts in `measure_item_content` and the style save and restore around them | Nothing for grid |
| PR 2 | `compute_table_intrinsic` and its file; the two probe layouts per cell in `compute_column_widths` | Nothing for tables |
| PR 3 | `max_content_width`; `shrink_to_fit_width` in positioned/constraints.rs (the second function of that name); the inline min(preferred, available) in `layout_float` | No second measure anywhere |

After the last unit a search for `LayoutInput::probe` under crates/layout/ finds only: the block-extent
question (§5.1; the orthogonal case in `intrinsic_on_parent_axis` and what PR 4 makes of it), layout passes
that need a box (flex cross size, grid item placement, positioned layout, table cell layout) and multicol
balancing. Each unit's plan lists the remaining call sites and says which of these each one is.

## §6. Units, order and edges

### §6.1 Units

| Unit | Deliverable | Why here | Waits for |
|---|---|---|---|
| PR 1 | Box rule and the two questions; atomic inlines count in the inline measure (rows 10, B) | Every later unit calls it: a cell, an item or a float that holds an image or a button. Without it an item that holds only a button or an image would measure 0 once PR 5 stops probing | L1's first font PR; II-0 and II-1 (facts 2 and 3 below) |
| Entry PR | The measure entry handed down beside the layout entry, over one classification (§5.2). No change of behaviour | PR 5, PR 2 and PR 3 reach the measure through it | PR 1; L1's positioning PR and first font PR (same functions, §6.2; §10.1 D16) |
| PR 5 | Flex: items measured, not probed; one item list for layout and the measure; gaps (rows 7, F) | The 502px links (§1). Flex is on more pages than auto-width tables or shrink-to-fit floats | PR 1; the entry PR; L1's positioning PR; BF-2 for one case (below; §10.2 D22) |
| PR 4 | Grid: items measured, not probed; area tracks; empty `fr`; vertical limits; the block-extent question and orthogonal atomics (rows 1, 2, 5, G, 3/4) | The 1024px columns (§1) | PR 1; the entry PR (by order, not by need: the grid crate reaches the measure today); L1's positioning PR; BX-2b; the measurement of §10.2 D9; BF-2 as for PR 5 |
| PR 2 | One column measure; CSS Tables 3 §3.9.1 and §3.9.3; centring (rows 6, 11, T, T2) | After flex and grid by what pages show | the entry PR; `layout-table-track-boxes`, then BF-2, then BF-3 (§10.1 D10); L1's positioning PR |
| PR 3 | Floats and absolutely positioned boxes fit with the one measure (row 9) | Last in the chain, but free to go earlier (§10.1 D17): it needs only the entry | the entry PR; L1's positioning PR and its follow-ups (§10.2 D13). Row 9's 57×43 for a grid whose tracks come from `grid-template-areas` also needs PR 4 (row 1) |
| Text-item PR | A run of direct text in a flex or grid container is an item (rows 8, F1; §6.4) | Its own slot and plan (§10.1 D14). It adds no box and waits for no box work | II-1; L1's first font PR. Not BX-2c |

**What PR 5 and PR 4 get from their predecessors, and what they do without PR 2.** They run before the
table work, so for a table inside a flex or grid item:

- A table as an item, or inside one, contributes what the table arm of the measure gives on main:
  `compute_table_intrinsic`, with rows 6, 11 and T2 still wrong, and a stated `width` on the table returned
  as it is. On main the item is probed by `layout_table`, which fills the probe (row T), so its base size
  is the container's width. The measured value is the content-based one. That is no worse than main
  (derived, not measured); PR 5's and PR 4's plans each pin it with one test.
- The measure runs before table fixup (`#11-intrinsic-measured-before-table-fixup`, BF-2's). A probe is a
  layout, so on main an item's probe sees the item's children after `ensure_table_wrappers`; the measure of
  the same item, on the first layout, sees them before. For an item that holds a table part with no table
  round it (a lone `display: table-cell`), the first and the second layout can then differ (derived). So
  BF-2 lands before PR 5, or PR 5's plan shows by a test of that case, first layout against second, that
  the value is main's (§10.2 D22). The same holds for PR 4.

**Before PR 1.** What PR 1 needs from the earlier work, stated as facts about main and not as PR names:

1. From L1's first font PR (`#11-text-no-per-character-font-selection`): the text of an inline item is
   measured as runs of (range, font), not with one font for the item. That PR edits inline/measure.rs, the
   file PR 1 edits, and PR 1 is written on its code (§7.1(c)).
2. From inline images: an inline-level replaced element that has its replaced component is one
   `InlineItem::Atomic` in the list `collect_inline_items` returns. Until then an `<img>` is absent from the
   list and PR 1 has nothing to count.
3. From inline images: an inline-level box takes its own margin box on a line, with auto margins as zero.
   Today a replaced box, or a box with a set width, is laid out with the margins of a block-level box, so
   its margin box is as wide as the container and the next item wraps (the reading of
   handoff/layout/inline-images.md; for this memo only the comment that says so in
   `persists_atomic_inline_as_box_member`, elidex-layout-block/src/inline/tests/inline_flow/atomic.rs, was
   read). The cases of §7.7 marked ≡ compare the measure with the laid-out line and cannot pass without it.

Inline images are three PRs (§10.1 D18): II-0 gives fact 3, II-1 gives fact 2, II-2 is baseline alignment.
PR 1 needs facts 2 and 3 from whichever PRs carry them. PR 1 does not need baseline alignment, because it
leaves orthogonal atomics out (§7.5): for an atomic in the container's own orientation, alignment moves the
item on the block axis of the line and leaves its inline size alone. For an orthogonal atomic the line's
block extent lies on the parent's inline axis, so PR 4, which takes them, comes after II-2.

The Layout lane's order before PR 1 is BF-1, table text, inline images, the nowrap fix if it is small
(§10.1 D6). L1's font PR comes after BF-1 and table text. Where PR 1 and the entry PR stand to II-2 is
open (§10.2 D21). BF-1 (f20631eb2) edits elidex-layout-block/src/intrinsic/table.rs and the table fixup,
and no function of PR 1's (read from its diff against main). Table text (d52843a61) edits the flush in
block/children/helpers.rs and inline reconcile and pack, not `max_content_width` (the plan review's
reading; not read for this memo).

### §6.2 Edges to L1's open work

Read from handoff/codex-lanes/l1/ssot.md (top block) and from the branches themselves.

| L1 work | What it touches (read from the branch, unless said) | Our units in the same functions | Order |
|---|---|---|---|
| First font PR (`#11-text-no-per-character-font-selection`) | inline/collect.rs, styled_run.rs, measure.rs, mod.rs and pack (from PM 2103; the branch was not read) | PR 1: inline/measure.rs, and it reads the item list | L1's PR lands first; PR 1 starts from a main that has it (§7.1(c), §7.8) |
| Positioning, branch `l1-document-positioned-layout` (`#11-fixed-element-without-layout-box`). Functions read at b27f7932; at 083df4682 its diff is in block/children/stack.rs, block/mod.rs, positioned/layout.rs and mod.rs, the lib.rs of flex, grid, multicol and table, and layout/mod.rs | `layout_table` (four hunks), `dispatch_layout_child`, `dispatch_inner`, `layout_root`, `layout_block_inner`, `layout_positioned_children`, `layout_flex` and `layout_grid` in their lib.rs | PR 1: one call each in `stack_block_children` and `layout_block_inner` (§7.1). Entry PR: `dispatch_inner`, `dispatch_layout_child`, and the `layout_child` parameter of every layout function in that list. PR 2: `layout_table`. PR 3: positioned layout. PR 4: `layout_grid`. PR 5: `layout_flex` | L1's PR lands first; the entry PR and PR 2 to PR 5 start from a main that has it. PR 1 can land on either side |
| The five positioning follow-ups (SSoT line 1) | Not listed in the top block | Unknown; PR 3 is the likely meeting point | Question for the PM before PR 3's plan (§10.2 D13) |
| BX-0, branch `layout-rc-bx0-plan` at 350c393c | No file under crates/layout/. It adds a ratchet over readers of layout boxes and render constructs, with allowlists | None in the same functions. A unit of ours that adds a reader of `LayoutBox`, or a component that rendering writes (§9, point 4), must add its census row once BX-0 is in | PR 1 adds neither (§7.6). Checked again in each later plan |
| BF-3 (`collect_col_info`), BF-4 (`collect_row_group_infos`), BF-5 (`is_cell_empty`), written by L1 | Table structure readers in elidex-layout-table | PR 2 reads `col` widths through `collect_col_info` | PR 2 after BF-3; no shared function with BF-4 and BF-5 |
| Screen layout publication (plan 2091) | `layout_root` and the publication of boxes | None | None |

The entry PR changes the signature of every function that takes `ChildLayoutFn`, in every layout crate. It
is small in logic and wide in lines, so it meets every open branch that edits those functions. It lands
after L1's positioning PR and first font PR and before II-2, and the lane tells the PM a day ahead (§10.1 D16).

### §6.3 Edges inside the Layout lane

- **The line-box memo's min-content prerequisite PR** (docs/plans/2026-08-line-box-decorated-inline-content.md,
  §8) owns the segmentation and the trimming of both inline passes: joining across items, UAX #14 breaks,
  trailing spaces. It edits the same file as PR 1. PR 1 lands first (§10.1 D3): it adds the atomic term only
  and keeps the segmentation it finds, so the prerequisite can replace the segmentation under it. Row 10 is
  the defect of `#11-inline-atomic-intrinsic-contribution`, and PR 1 closes that slot. The line-box memo
  states this order since the commit that recorded D18.
- **Inline images** (`#11-replaced-inline-no-atomic-layout`; handoff/layout/inline-images.md) land before
  PR 1 (PM 2104) and change which elements are atomic and how wide an atomic is on a line (§6.1, facts 2
  and 3). PR 1 reads the item list and never asks which elements are atomic, so its code is the same with
  or without them; its tests are not (§7.7). Elements that have no replaced component (a `<canvas>` never
  drawn, a `<video>`) stay with IBP-layout and are absent from the list and from the measure alike.
- **The nowrap fix** (`#11-white-space-nowrap-ignored-by-line-breaking`) lands after inline images and
  before PR 1 if it is small (§10.1 D6). Whichever PR makes layout stop wrapping under `nowrap` makes the
  inline measure stop too, in the same PR (invariant A). If that is before PR 1, PR 1 keeps the rule in the
  one function and applies it to atomics (§7.3).
- **BF-2** (`#11-intrinsic-measured-before-table-fixup`) moves fixup ahead of layout. Today
  `shrink_to_fit_input` measures before `ensure_table_wrappers` runs in `dispatch_inner` (read). PR 2 makes
  every auto-width table depend on the measure, so BF-2 lands before PR 2. PR 5 and PR 4 come earlier and
  meet the same order for a table part inside an item (§6.1, §10.2 D22).
- **BX-2b** removes the blockify write in `collect_grid_items` and the style save and restore. PR 4 deletes
  the probes those protect. BX-2b first.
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

## §7. PR 1 in detail

### §7.1 What changes

All in crates/layout/elidex-layout-block/src/, except call sites in the grid crate and the orchestrator,
and the tests. PR 1 starts from a main that has L1's first font PR, II-0 and II-1 (§6.1); §7.8 lists what
is checked on that main before code.

PR 1 is cut to what PR 5 needs: the content sizes and the contribution of an item without a layout of
it, right also when the item holds an image, a form control or an `inline-block`. What is left out, and
which unit takes it:

| Left out of PR 1 | Taken by | Until then |
|---|---|---|
| Orthogonal atomic inlines, and the block-extent question (§7.5) | PR 4 | They count zero, as on main |
| A table box whose stated width is below its content's minimum (CSS Tables 3 §3.9.1) | PR 2 | The stated width is the contribution, as on main |
| The flex, grid and table rules that combine content sizes with `OwnSizing` (§5.1, §8) | PR 5, PR 4, PR 2 | Probes, as on main |
| A percentage `height` on a replaced box (§4) | not this program | The measure and layout agree, on the natural size |

**(a) The box rule** — intrinsic/mod.rs. `explicit_intrinsic` is replaced by `OwnSizing` (§5.1) and its
`contribution`. `OwnSizing` is read from the style; the asked axis picks `width` or `height` and their
minimum and maximum:

- A length becomes a content-box length: under `box-sizing: border-box` it loses padding and border,
  floored at zero. This holds for the preferred, the minimum and the maximum size, and for every box,
  replaced or not (CSS Sizing 3 §3.3: `box-sizing` "affects the interpretation of all sizing properties").
- A percentage on the asked axis is cyclic (§5.2.1). A minimum becomes zero (rule 4). A preferred or a
  maximum size becomes `Cyclic`. Percentage padding and margins are zero; auto margins are zero.
- `replaced`: `replaced_size` answers for the box (an image with data, a form control with its state, an
  iframe).
- `compressible`: rule 3 of §5.2.1 applies. That is an image, an iframe, and a form control whose kind is
  not `Button`, `SubmitButton`, `ResetButton` or `Color`. §5.2.2 lists `input` of a type that is not
  button-like, `select` and `textarea`; a `button` element is not in the list. One predicate in elidex-form,
  beside `form_intrinsic_size`, says which kinds; when IBP-classify lands it takes that program's answer.
  A control that is not compressible follows rule 1, like a box that is not replaced.
- `transferred_min`: for a replaced box with a natural ratio, the minimum size of the other axis if it is
  a length (a percentage is zero), taken through the ratio.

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
min-content and the max-content go through these steps apart, because the rules differ between them.

For a block with `min-width: 100px` and short text the contribution is now 100; this is new for every caller.

The content sizes of a replaced box are what layout's replaced sizing gives when the size on the asked
axis is auto: the natural size, or the other axis's stated length through the ratio (CSS2 §10.3.2, as
`resolve_replaced_width` and `resolve_replaced_height` apply it). The two functions become callable from
the measure with that size taken as auto. Their existing callers get the same values.

**Layout shares the rule, and changes with it.** `AxisSizing`'s `constrained` (block/sizing.rs) skips the
`box-sizing` adjustment of the minimum and maximum for a replaced box, through its `replaced` parameter
(read). Layout has the same error: an image of natural width
60 with 5px padding on each side, `box-sizing: border-box` and `max-width: 30px` gets a 40px border box,
not 30 (derived). PR 1 removes the parameter. Its two callers that pass it, `layout_block_inner` and
`resolve_block_height`, then clamp a replaced box as any other, and `OwnSizing` resolves a minimum or
maximum length through the same function. So layout changes in PR 1, for a replaced box with
`border-box`, a minimum or maximum size, and padding or border. Because the placed box and the measure
share the function, a test that only compares them cannot see this error; §7.7 case 22 states the values.
Whether this fires the trigger of `#11-button-descendant-layout` is §10.2 D23.

**(b) The entries** — intrinsic/mod.rs:

```rust
/// A box's own sizing on the horizontal or vertical axis (§5.1). Reads the style; walks nothing.
pub fn own_sizing(dom: &EcsDom, entity: Entity, horizontal: bool) -> OwnSizing

/// Min-content and max-content sizes of `entity`'s content box on its own inline axis
/// (CSS Sizing 3 §5.1): preferred size taken as auto, no minimum or maximum, no edges.
pub fn content_sizes(
    dom: &mut EcsDom, entity: Entity, env: &LayoutEnv<'_>, grid: GridIntrinsicFn,
) -> IntrinsicSizes

/// Outer contribution of `child` on its container's inline axis: the box rule over the content
/// sizes, with padding, border and the margins on that axis (CSS Sizing 3 §2.2, §5.2.1).
pub fn intrinsic_contribution(
    dom: &mut EcsDom, child: Entity, container_horizontal: bool,
    env: &LayoutEnv<'_>, grid: GridIntrinsicFn,
) -> IntrinsicSizes
```

`compute_intrinsic_sizes` and `intrinsic_on_parent_axis` keep their signatures and return the border-box
form of the contribution (no margins); table cells keep calling the second, since a cell has no margins.
`with_inline_margins` goes into `OwnSizing`. The three places that call `intrinsic_on_parent_axis` and
then add margins by hand call `intrinsic_contribution` instead: the block walk of `compute_block_intrinsic`,
`collect_child_intrinsic_sizes`, and the `col_contribs` closure of `compute_grid_intrinsic`
(crates/layout/elidex-layout-grid/src/helpers.rs). `inner_intrinsic_sizes` is deleted; its two callers,
`shrink_to_fit_input` (crates/layout/elidex-layout/src/layout/mod.rs) and the item sizing in
elidex-layout-grid/src/position.rs, ask `content_sizes`. The `grid` parameter is today's pointer; the
entry PR removes it (§5.2).

**(c) The inline measure** — inline/measure.rs. L1's first font PR lands before PR 1 and edits this file:
after it the text of an item is measured as runs of (range, font), not with one font for the item (PM 2103).
PR 1 is written on that code. This memo does not fix that PR's types, names or signatures; it fixes what
PR 1 does to the function it finds:

- **One function, both sizes, one pass.** At the planning base there are two functions,
  `min_content_inline_size` and `max_content_inline_size`, each with its own pass over the item list. PR 1
  leaves one function that returns `IntrinsicSizes`. If the font PR has already merged them, PR 1 keeps its
  function.
- **PR 1 measures no text.** For a text item it takes the widths the font PR's measured runs give, through
  whatever that PR leaves in this file: for max-content the width of the item's runs, for min-content the
  widest piece between the break points the function uses then. PR 1 changes neither the widths nor the
  break points, so every text-only value is the same before and after PR 1.
- **It measures one run.** Its `children` are the children of one inline run (see (d)), never a list
  that holds a block-level child.
- **One new parameter**, the contribution of an atomic:

```rust
/// Min-content and max-content inline sizes of one inline run's content.
/// `atomic` gives the outer contribution of an atomic inline on this context's inline axis.
pub(crate) fn inline_content_sizes(
    // ... the parameters the measure has after the font PR, unchanged. At the planning base:
    // dom: &mut EcsDom, children: &[Entity], parent_style: &ComputedStyle, parent_entity: Entity,
    // font_db: &FontDatabase
    atomic: &mut dyn FnMut(&mut EcsDom, Entity) -> IntrinsicSizes,
) -> IntrinsicSizes
```

It reads the item list `collect_inline_items` returns — the list layout packs, after white-space collapsing
and text transforms — and walks it:

| Item | min-content | max-content |
|---|---|---|
| `InlineItem::Text` | as the font PR leaves it | as the font PR leaves it |
| `InlineItem::Atomic` | max with the atomic's min-content contribution | add the atomic's max-content contribution |
| `InlineItem::Placeholder` (absolutely positioned) | nothing | nothing |

A forced line break ends a line: the max-content sum starts again after it, and the widest line counts
(CSS Sizing 3 §2.1). The forced-break PR (`#11-br-and-wbr-have-no-effect`, before PR 1) does this for text; PR 1
keeps it when atomics join the sum.

The result's max is floored by its min, and both by zero. The item list owns its data, so `dom` is free for
the `atomic` call between items. An inline `<img>` needs no row of its own: after inline images it is an
`InlineItem::Atomic` like any other, and the box rule of (a) gives its size.

**(d) The block measure: one walk, runs and blocks** — intrinsic/block.rs. Today the mixed branch of
`compute_block_intrinsic` measures every child in a loop, block-level or not, and then hands the same
whole list to the inline measure (read). While atomics count zero the second pass adds nothing for them.
Once they count, an `inline-block` beside a block would be measured twice, by the loop and by the atomic
term, and two runs on different lines would be added together. So PR 1 replaces both passes by one walk
that sees each child once, the way `stack_block_children` (block/children/stack.rs) lays them out:

- One function says of a child which of three it is: not placed (`display: none`, absolutely positioned),
  block-level (`is_block_level`), or inline-level. `stack_block_children` and the measure both call it;
  neither keeps tests of its own.
- Consecutive inline-level children are one run. A block-level child ends the run (the anonymous block
  boxes of CSS2 §9.2.1.1, the section `flush_inline_run`'s callers cite).
- A block-level child gives `intrinsic_contribution`. A run gives (c), called with
  `|dom, e| intrinsic_contribution(dom, e, horizontal, &env.deeper(), grid)`, where `horizontal` is the
  writing mode of the element that holds the run. For an atomic whose writing mode is orthogonal to it,
  the closure returns zero (§7.5).
- **Sizes add inside a run; between runs and blocks the largest wins**, for min-content and for
  max-content alike. A 40px `inline-block`, an empty block and a 60px `inline-block` give 60, not 100.

Inside a run the measure reads layout's item list and adds no rule of its own. `collect_inline_items_inner`
walks into every element of a run that is not atomic, also one whose `display` is block-level, and treats
it as an inline box (read). Layout packs that list, so the measure counts it the same way. Splitting such
a block out of its inline parent is `#11-block-in-inline-anonymous-block-split`, not this program's. What
PR 1 guarantees is that a block-level *child* of the measured box is never handed to the inline measure,
so nothing inside a sized block reaches its parent's line.

The text branch of `collect_child_intrinsic_sizes` calls (c) the same way. `max_content_width` (floats
and positioned boxes) already splits runs at blocks (read). It calls (c) with a closure that returns zero
and keeps its slot comment: it has neither the environment nor the grid pointer, and PR 3 deletes it. So
a float or an absolutely positioned box whose only content is an image or an `inline-block` stays 0 wide
until PR 3, also after inline images make the image visible (§10.1 D17). The doc comments in measure.rs
that say atomics contribute zero go, and so does the slot comment in `compute_block_intrinsic`.

### §7.2 Recursion and depth

An atomic's contribution is `compute_intrinsic_sizes` on the atomic with `env.deeper()`, the same step a
block child takes. `compute_intrinsic_sizes` and `intrinsic_on_parent_axis` return zero at
`MAX_LAYOUT_DEPTH`; nothing new is needed. Inline elements between the container and the atomic do not add
depth to `env`: `collect_inline_items_inner` has its own counter with the same limit, and at the limit it
stops collecting, so the atomic is then absent from the measure and from layout alike.

The measure of an atomic does not run layout. An orthogonal atomic, the one case that would, counts zero
in PR 1 (§7.5).

### §7.3 Line breaking around atomics, for min-content

CSS Text 3 §5.5: "there is a soft wrap opportunity before and after each replaced element or other atomic
inline", and out-of-flow boxes and inline box boundaries introduce none. In layout an atomic is one pack item
(`build_pack_items`), and `place_item` starts a new line before any item that does not fit on a line that
already holds something. Under a min-content constraint every item therefore stands alone, and the atomic's
candidate is its own outer min-content contribution — the row of §7.1(c).

Two parts of §5.5 are not in layout today, and PR 1 does not put them in the measure, so that it counts
what layout places:

- no opportunity between an atomic and an adjacent character of class GL, WJ or ZWJ, U+00A0 excepted;
- no wrapping at all under `white-space: nowrap` (`#11-white-space-nowrap-ignored-by-line-breaking`,
  §10.1 D6). If that fix is on main when PR 1 starts, layout no longer wraps under `nowrap` and the measure
  it finds already follows; PR 1 then extends the rule to atomics: under `nowrap` an atomic adds to
  min-content as it adds to max-content (§7.7, case 19).

When the min-content prerequisite PR (§6.3) joins text across items, two things about an atomic are kept
apart. Text is never joined across an atomic: that guard is that memo's cell 25f, and PR 1's test of `a`, a
zero-width atomic and `b` (§7.7, case 12) gives it a base that is already green. A break beside an atomic
is not unconditional: the GL / WJ / ZWJ exception above takes it away, and that memo owns the rule.

A forced break is a third thing. Layout ends the line at one, and the measure adds across it (read at the
planning base). Under `white-space: pre`, a 40px and a 60px atomic with a line feed between them give a
max-content of 100 where 60 is right (derived). Text has the same error today; it is the prerequisite PR's
instance 7. PR 1 has no case with a forced break, and that plan takes the atomic variant.

### §7.4 White space

PR 1 changes no white-space handling. `collapse_inline_whitespace` already treats an atomic as content: a
collapsible space after it is kept, and leading white space before the first item collapses away. So for two
atomics with a space between them, max-content is the two contributions plus one space, and min-content is
the larger contribution (a space-only run has no word).

A collapsible space at the end of the content, also after an atomic, is added to max-content but hangs in
layout. That over-count exists today for text and is the min-content prerequisite PR's (its instance 5). PR 1
does not widen the class; §7.7 has no case with trailing white space, and the prerequisite's plan takes the
atomic variant.

### §7.5 Writing modes, and orthogonal atomics

The inline measure works on the inline axis of the element that holds the inline content. Layout, for a
vertical inline formatting context, takes the atomic's physical height as its inline size
(`layout_atomic_items`). `intrinsic_contribution` with `container_horizontal = false` gives the same for
an atomic in the container's own orientation: its own inline sizes (the box rule reads `height`,
`min-height`, `max-height`) plus top and bottom margins.

**An orthogonal atomic is left out of PR 1 and counts zero, as on main.** The reason is the cost and the
value of the one path that exists for it (read):

- `intrinsic_on_parent_axis` measures the child, then lays it out as a probe to read its block extent.
  For an auto-width `inline-block` the probe goes through `dispatch_inner`, where `shrink_to_fit_input`
  measures the same box again. Today the inline measure stops at an atomic, so this never nests. Through
  the atomic term, a chain whose writing mode alternates at each level would measure the child twice per
  level, so the count doubles with depth (derived).
- The probe gives the child its max-content inline size. Layout gives it a size from the available space
  (CSS Writing Modes 4 §7.3.1), so text that wraps there makes a block extent the probe understates.

Orthogonal block children take this path today and are not changed by PR 1. PR 4 takes orthogonal atomics
together with the block-extent question (§5.1), under these constraints for its plan: the probe is fed
the inline size the measure already has, so that the layout does not measure again; a count test on a
chain whose writing mode alternates at each level; tests where the available space of §7.3.1 is definite
and where it is not; and a check that no box, style or flow the probe wrote outlives the final layout
(§9). PR 1 pins today's zero with a control (§7.7, case 9).

### §7.6 Percentage sizes

| On the atomic | min-content | max-content | Rule (CSS Sizing 3 §5.2.1) |
|---|---|---|---|
| `width` percentage, not compressible | as auto | as auto | 1 |
| `width` percentage, compressible | 0, floored by the other axis's minimum through the ratio | as auto | 3, 2 |
| `max-width` percentage, not compressible | none | none | 1 |
| `max-width` percentage, compressible | 0, with the same floor | none | 3, 2 |
| `min-width` percentage | 0 | 0 | 4 |
| margin or padding percentage | 0 | 0 | 4 |

"Compressible" is the set of §7.1(a). An image of natural size 60×30 with `width: 50%` and
`min-height: 20px` has a min-content contribution of 40 and a max-content contribution of 60 (derived).
In every row the min-content is then floored by the box's own length minimum.

Layout then resolves the percentage against the real containing block, and "the contents might thus overflow
or underflow" (§5.2.1). In these cells the measure and the placed box may differ by rule; the agreement check
of §7.7 leaves them out and asserts the values directly.

PR 1 adds no reader of `LayoutBox`: the measure reads styles, natural sizes and the item list.

### §7.7 Tests, red before PR 1

In the test module of crates/layout/elidex-layout/src/intrinsic/mod.rs (measure) and under
crates/layout/elidex-layout/src/layout/tests/ (laid-out boxes). "Before PR 1" is the main PR 1 starts from,
with L1's font PR and inline images in (§6.1). Each case states the measure's two values; cases marked ≡
also lay the container out at a zero and at a very large width and assert that the widest line equals the
measured value, which is invariant A as a test. Text in ≡ cases is single ASCII words, so that the
segmentation defects of §6.3 do not enter.

The ≡ check needs fact 3 of §6.1. Until an inline-level box takes its own margin box on the line, a
replaced atomic or one with a set width is as wide as its container, and the widest line at the large
width is the container's width, not the measured value. With fact 3 the two agree: the line takes the
margin box with auto margins as zero, and the contribution is the outer size with auto margins as zero
(CSS Sizing 3 §2.2). Cases 1, 3, 4, 8, 9, 10, 15 and 18 hold an atomic of that kind.

| # | Case | Expected | Before PR 1 |
|---|---|---|---|
| 1 ≡ | Block with one 40px `inline-block` | 40 / 40 | 0 / 0 |
| 2 | Row 10's fixture: that block as the only child of a grid item | used width 40 | 0 (measured at 3fb1140d) |
| 3 ≡ | `ab`, a 40px `inline-block`, `cd`, a 60px `inline-block` with 5px side margins | min = max(40, 70, the words); max = the sum | text only |
| 4 ≡ | `inline-block` image, natural 60×30 | 60 / 60 | 0 / 0 |
| 5 | The same image with `width: 20px`; with `height: 15px` only; as a `display: block` child with `width: 20px` | 20; 30; 20 | 0; 0; 60 |
| 6 | Auto-width `inline-block` holding `x`, with `min-width: 100px`; with `max-width: 5px`; the same two as block children | 100; 5; 100; 5 | 0; 0; the text width twice |
| 7 | §7.6's table, one case per row, and its 60×30 image | as the table; 40 / 60 | 0, or the content |
| 8 ≡ | A button and a text input (`FormControlState`), `inline-block` by UA rule | the size `form_intrinsic_size` gives, plus edges | 0 / 0 |
| 9 | Vertical container with a 40×20 `inline-block` (≡); horizontal container with a `vertical-rl` 40×20 `inline-block` | 20 plus vertical margins; 0 (control: orthogonal, PR 4 turns it, §7.5) | 0; 0 |
| 10 ≡ | An `inline-block` inside a `span` inside an `inline-block` | the inner size, at both levels | 0 |
| 11 | Atomic with `position: absolute`; with `display: none`; with `position: relative` | 0; 0; counted | 0; 0; 0 |
| 12 | `a`, an `inline-block` of width 0, `b` | min = max of the two letters, not their sum | the same (guard) |
| 13 | Two 30px `inline-block`s with a space between | min 30; max 60 plus one space | 0; one space |
| 14 | An inline table cell, a flex item and a grid item that each hold only an `<img>` with no `display` set | the image width | 0 |
| 15 ≡ | An `<img>` computing to `display: inline`, natural 60×30; the same with `width: 20px` | 60 / 60; 20 / 20 | 0 / 0, with its box on the line at 60 and at 20 |
| 16 | A float and an absolutely positioned box, each holding one `inline-block`; each holding one `<img>` | unchanged by PR 1: content width 0 (control; PR 3 turns it) | the same |
| 17 | `inline-block`s nested 12 deep: calls of the inline measure during one layout | at most 78, §9 | none through the atomic term (the fit of each auto-width level runs today too) |
| 18 ≡ | An `<iframe>` computing to `display: inline`, no size set | the size `replaced_size` gives for it, in both | 0 / 0, with its box on the line |
| 19 | Only if the nowrap fix is on main (§7.3): two 30px `inline-block`s with a space between, under `white-space: nowrap` | min = max = 60 plus one space | min 0 |
| 20 ≡ | A 40px `inline-block`, an empty block and a 60px `inline-block`, children of one block | 60 / 60 | the same (guard: adding across the block gives 100) |
| 21 | A block with `width: 50px` that holds a 200px `inline-block`, beside the text `x` | 50 / 50 | the same (guard: nothing inside a sized block reaches its parent's run) |
| 22 | An image of natural width 60 with 5px padding on each side and `box-sizing: border-box`: with `max-width: 30px`; with `min-width: 90px`; with both; with `max-width: 6px`. Each as a block child and inline, measured and placed | border box 30; 90; 90; 10, in the measure and in layout | placed 40; 100; 100; 16 (derived) |
| 23 | A text input and a `<button>`, each with `width: 50%` | input: 0 / its size; button: its size in both, plus edges | 0 / 0 |
| 24 | A mixed chain 12 deep: at each level an empty block beside an auto-width `inline-block` that holds the next level. Measures of the innermost box | 1 for one measure of the outermost box; at most 12 during one layout (derived) | none through the atomic term. A walk that measured the `inline-block` once in the child loop and once as an atomic would give 2048 for one measure (derived) |
| 25 | An image of natural size 60×30 with `height: 50%`, in a block of `height: 40px` | 60 / 60, and placed 60 wide (control; §10.2 D25) | the same |
| 26 ≡ | A 40px `inline-block`, `<br>`, a 60px `inline-block` | 60 / 60 | 0 / 0 |

Inline images give an inline `<img>` its box before PR 1, so case 15 is red before PR 1 and green after.
Cases 15 and 18 depend on fact 2 of
§6.1; if inline images land without the `<iframe>`, case 18 goes back to a control (no item, 0 / 0) and
§7.8 records it.

Existing tests of text-only content must pass unchanged.

### §7.8 Checked on main before code

PR 1's plan is written against the planning base, and two pieces of work land between. Before code the
driver checks these on the main PR 1 starts from, and brings a difference to the PM instead of working
round it:

| Check | If it does not hold |
|---|---|
| The inline measure and inline layout take text widths from the same measured runs | ≡ cases with text fail for a reason that is not PR 1's; the difference goes to L1 |
| An inline `<img>` with a decoded picture is an `InlineItem::Atomic` (fact 2) | Cases 14 and 15 cannot be written; PR 1 waits |
| An `inline-block` with a set width, alone on a wide line, has a margin box of its own width (fact 3) | The ≡ cases cannot pass; PR 1 waits |
| Whether an inline `<iframe>` is an item | Case 18 is red or a control accordingly |
| Whether the nowrap fix is in | Case 19 is in or out, and §7.3's second bullet reads accordingly |
| The item sizing in elidex-layout-grid/src/position.rs asks `inner_intrinsic_sizes` only for an item whose inline size is auto | `content_sizes` would change its value; the difference goes to the PM |
| The other callers of `adjust_min_max_for_border_box` (positioned, flex, multicol, table) make no exception for a replaced box | An exception goes to the unit that owns the caller (PR 3, PR 5, PR 2); one in multicol goes to the PM |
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
  larger (§4.5).
- *Columns.* The main axis of a column container is not the container's inline axis, so an item's main
  size is a block extent (the third question of §5.1, PR 4's; PR 5's plan says what it does before PR 4).
  A multi-line column container's inline size is its cross size, §9.9.2, not the largest item:
  `compute_flex_intrinsic` gives 20 for two 20px columns.
- *Tables and table parts inside an item*: §6.1.
- Row 7 (gaps) is placement only.

**PR 4 (grid).** Items are measured, not probed; rows 1, 2, 5 and 3/4. Constraints for the plan:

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
- *Orthogonal atomics* (§7.5), and BX-2b before it (§6.3).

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
  minimum of 20 has 20 (§3.8.2: "max(min-width, min-content width)", with `width` entering only the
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
- Vertical writing modes with a containing block that is not square, and right-to-left.
- Table parts inside the float, before fixup: as for PR 5 (§6.1).

## §9. Cost

Where it could grow:

- **Nested atomics.** Before PR 1 an atomic ends the measure's recursion (it counts zero). After it, the
  measure of a box walks the whole inline subtree, and layout asks again at every auto-width atomic on the way
  down. For atomics nested d deep that is d(d+1)/2 inline measures: 78 at depth 12, about 500 000 at the depth
  limit of 1000. Block children already behave this way today.
  The bound holds only if a measure of a box measures each child once (§7.1(d)); a walk that measured an
  `inline-block` beside a block twice would double at every level instead (§7.7, case 24).
- **Orthogonal children.** Each is one probe layout inside the measure, and for an auto-width `inline-block`
  that layout measures again (§7.5). PR 1 adds no way into this path; PR 4 removes the second measure.
- **Scroll containers** are laid out twice by `dispatch_layout_child`, once to find the scroll frame. The
  first pass sets `measuring`, and a pass that has it does not branch again (read). So k nested scroll
  containers run the innermost k + 1 times, not 2^k (the plan review's count; how the flag reaches the
  children was not read for this memo). A measure inside them is repeated as often.
- **Tables, flex and grid** today lay each cell or item out two more times to measure it; a table nested d
  deep costs 3^d cell layouts. PR 2, 4 and 5 replace those layouts by one measure each, so they lower the
  cost.

What keeps it bounded:

1. The measure never lays out, except for an orthogonal child. PR 1 adds no layout call. A probe is not a
   read: it writes `LayoutBox`es and moves them, and on its way styles and the tree can change (blockify in
   the grid measure, table wrappers after a fit). `is_probe` and generation 0 hold back only part of that.
   A unit that adds a way into a probe shows that nothing the probe wrote outlives the final layout.
2. The depth limit, as today.
3. A count test per PR (§7.7 cases 17 and 24 for PR 1; nested tables at depth 4 for PR 2, where the count must fall
   against main). The counter is a `#[cfg(test)]` thread-local, as `SOLVE_COUNT` in block/replaced.rs.
4. Contributions are not kept between calls now (§10.1 D5). If a count test shows growth beyond the stated
   bound, the answer is to keep each box's two contributions as a component on the entity, not a table
   beside the tree, under three conditions:
   - It waits for BX-2b and BF-2. Until then layout writes styles and tree during a pass (blockify, the flex
     relayout) and fixup runs after the first measure, so a kept value can go stale within the pass.
   - It is invalidated by the contract that already exists for "has the input of rendering changed": the
     version or generation rendering asks the ECS for (the PM's dependency-order.md, §4, X32, as the
     architect's review names it; not read for this revision). Layout does not make a pass number of its
     own as a second generation.
   - A kept value answers one question. The version says the input has not changed; it does not tell two
     questions apart (axis, constraint, percentage reference, subgrid tracks, depth left). So either only
     content sizes are kept, which depend on the axis alone, or the key names the rest.
   - The component is an output of rendering. It gets a row in BX-0's census, and it joins BX-1's closed set
     of components a box-only entity may hold.

## §10. Decisions

The D-numbers are this memo's own; none is reused.

### §10.1 Decided

| # | Decision | Decided | Source |
|---|---|---|---|
| D1 | Where the measure chooses a formatting context, and how elidex-layout-block reaches the table, flex and grid measures | In the orchestrator crate, beside layout's choice. One classification that layout and the measure both match in full; one value handed down that holds the layout entry and the measure entry; the plugin-trait receiver is `#11-layout-model-trait-has-no-measure` (Layout, 2027-02-28). It is a PR of its own after PR 1, with no change of behaviour (§5.2) | Architect's review of fe3f7164, conditions 1 and 2; PM 2107 |
| D2 | Whether PR 1 carries the box rule (row B) | Yes, one PR, the box rule as its first commit. Without it PR 1 counts a sized image at its natural size, more than layout places | PM 2104 |
| D3 | Order of PR 1 and the line-box memo's min-content prerequisite PR; the fate of `#11-inline-atomic-intrinsic-contribution` | PR 1 first. PR 1 closes that slot as the same defect as row 10. The line-box memo's order text is corrected in that memo, on the same branch (§6.3) | PM 2104 |
| D4 | Whether PR 1 fires the trigger of `#11-button-descendant-layout` ("the next change to replaced sizing") | Not triggered, for PR 1 as it stood then: it read `replaced_size` and the two `resolve_replaced_*` functions and changed none of them. PR 1 now also changes how layout clamps a replaced box; that part is asked again (§10.2 D23) | PM 2104 |
| D5 | Keeping contributions for a layout pass | Not now. If the count tests of §9 show a need: a component on the entity, after BX-2b and BF-2, invalidated by the existing rendering-input version and not by a pass number of layout's own, with a BX-0 census row and a place in BX-1's closed set (§9, point 4) | Architect's review, condition 4; PM 2107 |
| D6 | `white-space: nowrap` is not read by line breaking | Slot `#11-white-space-nowrap-ignored-by-line-breaking` (Layout, 2027-01-15). After inline images and before PR 1 if it is small. Layout and the measure change in one PR (§6.3, §7.3) | PM 2104 |
| D7 | What the anonymous item for direct text is (rows 8, F1) | A layout result with a size, an origin and a baseline, held in the item list during layout. No DOM node, no entity, no stored `LayoutBox`; its lines are the `InlineFlow` on the run's first text node. One grouping rule shared by the two collectors, the flex measure and the painter (§6.4). BX-2c is not needed | PM 2152; it replaces the box-relation form of PM 2107 |
| D8 | Flex container sizes: CSS Flexbox 1 §9.9.1.1 or §9.9.1.2 | §9.9.1.1 in core. §9.9.1.2 is not built now; if it is needed it is compat, behind the flex plugin's gate. The G3 line and the tests are in §8 | Architect's review, condition 5; PM 2107 |
| D10 | PR 2's predecessors | `layout-table-track-boxes`, then BF-2, then BF-3, then PR 2; L1's positioning PR and the entry PR before PR 2 | PM 2104, 2107 |
| D11 | Ledger: rows B and F1 had no slot; `#11-auto-width-table-fills-container` was not found in the ledger file by name | Done by the PM | PM 2104 |
| D14 | When the text-item PR goes, and what PR 5 does about direct text until then | It does not wait for PR 5 or for BX-2c. It comes after inline images II-1 and L1's first font PR; where it stands to PR 5 and PR 4 is by cost, and this memo recommends before both (§6.4). Slot `#11-direct-text-in-flex-and-grid-not-an-item`, owner Layout, 2027-01-10. No unit stops the flex measure counting direct text. A `display: none` element between two text nodes splits them into two items; a comment does not (CSS Display 3 §1) | PM 2152, 2159 |
| D15 | A multi-column container is measured as a block container, while layout sends it to `layout_multicol` (§4, §5.2) | Slot `#11-multicol-intrinsic-size-as-block`, owner: PM, 2027-02-28. The right value is checked against the specification when the slot is taken. The entry PR keeps today's value and names the slot at the arm | PM 2152 |
| D16 | When the entry PR lands | After L1's positioning PR and L1's first font PR, before II-2. The lane tells the PM a day ahead; it changes the `layout_child` parameter everywhere (§6.2) | PM 2152 |
| D17 | From inline images until PR 3, a float or an absolutely positioned box that holds only an image has content width 0, and the image overflows it (§7.1(d)) | No second route in PR 1. PR 3 may come directly after the entry PR if the units before it in §1 cannot go yet | PM 2152, 2159 |
| D18 | The split of inline images into II-0, II-1 and II-2, and where II-2 goes | As proposed: II-0 (`#11-inline-level-box-fills-the-line`), II-1, L1's first font PR, II-2, the nowrap fix, then PR 1. PR 1 needs only facts 2 and 3 of §6.1. See §10.2 D21 | PM 2113 |
| D19 | The order of the units after the entry PR | PR 1, the entry PR, PR 5, PR 4, PR 2, PR 3. Auto-width flex items at 502px are the worst layout defect known on ordinary pages. PR 1 is kept to what PR 5 needs (§7.1) | PM 2159 |
| D20 | What the entry returns (plan review, IMP 5, 8, 9) | Two questions, content sizes and contribution, over one record of the box's own sizing; callers with a rule of their own combine from the record; no second measure and no probe (§5.1) | PM 2152 |

### §10.2 Open

| # | Decision | For | Recommendation | Decided by |
|---|---|---|---|---|
| D9 | Rows 3 and 4: are the content heights right on main? | driver | Measure before PR 4's plan (needs a cargo slot), with the available height and the percentage reference told apart. A row that turns out to need a text item moves to the text-item PR | Measurement |
| D12 | Replaced boxes without a natural size (CSS Sizing 3 §5.1: 300×150, or the aspect-ratio rules) | driver | Not in PR 1: `replaced_size` gives every replaced box a size today, and which boxes lack one is IBP-classify's | Scope; the IBP program owns replaced-ness |
| D13 | The five positioning follow-ups of L1: which functions | PM | Ask before PR 3's plan | §6.2 |
| D21 | D16 (the entry PR before II-2), D18 (PR 1 after II-2) and D19 (PR 1 before the entry PR) cannot all hold | PM | PR 1 after II-1 and L1's first font PR, then the entry PR, both before II-2. PR 1 no longer needs II-2: orthogonal atomics are out of it (§6.1, §7.5). The other way is the entry PR before PR 1: it needs nothing of PR 1's, and PR 1 is then written on the new value | Three decisions that meet |
| D22 | PR 5 and PR 4 now come before the table work. An item that holds a table part with no table round it is measured before fixup (§6.1) | PM | BF-2 before PR 5. It is fixup order, not the table measure, and it removes the case. Otherwise PR 5's plan must show by test that the first layout equals main's | Invariant A × E; no worse than main |
| D23 | PR 1 removes the `replaced` exception from layout's minimum and maximum clamp (§7.1(a)). Does that fire the trigger of `#11-button-descendant-layout`? | PM | No: it changes how `box-sizing` reads a minimum or maximum, not which boxes are replaced nor how a replaced box's content is sized | D4's trigger wording |
| D24 | Orthogonal atomic inlines go to PR 4, with the block-extent question (§7.5, §8) | PM | Yes. Grid rows and orthogonal children ask the same question, and PR 4 must settle it anyway. Until then they count zero, as on main | PM 2152 left the unit to this memo |
| D25 | A percentage `height` on a replaced box is not resolved by layout's replaced sizing, also when the containing block's height is definite (§4) | PM | Register a slot. The measure follows layout, so the two agree; both are wrong | Found by reading for this revision |

## §11. What was checked

Brief facts, checked against the source at 043d3d59e:

| Fact | Result |
|---|---|
| `max_content_width` is a second recursive measure, has no min-content, and both of its callers fit as min(preferred, available) | Right. It also reads physical `width` and horizontal edges in every writing mode, ignores margins, and treats a flex, grid or table child as a block. It does split inline runs at block children |
| `min_content_inline_size` / `max_content_inline_size` count text only | Right |
| Table, flex and grid lay children out at 1px and at a large width; an auto-width block fills it | Right for the table (1 and `f32::MAX / 4`) and for flex (1 for the automatic minimum; 1e6 for `flex-basis: content`). Not exact for the other two large probes: flex with `flex-basis: auto` and grid use the container width, not a large width. The effect is the same |
| `is_atomic_inline` tests the display type only | Right. An `<img>` computing to `inline` gets no item, no box and no place on the line, and neither does an `<iframe>`: ua.rs has no `display` rule for it. Only `input`, `textarea`, `select` and `button` are `inline-block` by UA rule and atomic |

Read for the plan review's findings, at eec64d7c2 (which holds the planning base): `compute_block_intrinsic`,
`collect_inline_items_inner`, `stack_block_children`, `max_content_width`; `resolve_replaced_width`,
`resolve_replaced_height`, `AxisSizing` and the callers of `constrained`; `replaced_size`, `form_intrinsic_size`;
`compute_intrinsic_sizes`, `explicit_intrinsic`, `inner_intrinsic_sizes`, `intrinsic_on_parent_axis`;
`auto_column_widths`; `measure_item_content`, `build_contributions`, `resolve_intrinsic_sizes`;
`compute_automatic_minimum`, `collect_flex_items`; `LayoutInput::probe`, `shrink_to_fit_input`, the `measuring`
test in `dispatch_layout_child`; `emit_inline_run`. Each was found as the review says. The per-finding record is
handoff/layout/umbrella-rev-eec64d7c-disposition.md.

One point where this memo goes another way than the review's example: the review gives 40 for an image
with `height: 50%` in a parent of definite height 40. Layout's replaced sizing does not resolve a
percentage `height` at all (read: `resolve_replaced_width`, `resolve_replaced_height`,
`resolve_block_height`), so the placed image is 60 wide. The measure follows layout (invariant A), and the
defect is named in §4 and §10.2 D25.

Section numbers and quotations for §5.1, §6.4, §7.1, §7.5 and §8 are from `.claude/tools/webref body`. It has no
headings for CSS2; the CSS2 section numbers here are the ones the source comments carry.

Not done: no test was run and no value was measured for this memo; the measured numbers of §1 and §4 are
those of handoff/layout/direct-text-items.md. Rows 3 and 4 are unmeasured on main; the five positioning
follow-ups were not read; L1's font branch, the inline-images code, table text, positioned/layout.rs and
constraints.rs, the render-constructs memo and dependency-order.md were not read; the entry PR, PR 2 to
PR 5 and the text-item PR have outlines, not plans.
