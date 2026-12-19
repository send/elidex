# One producer of min-content and max-content contributions

Layout · PM 2074, 2103, 2104, 2107 · slot `#11-intrinsic-contribution-producer` (with
`#11-auto-width-table-fills-container`, `#11-inline-atomic-intrinsic-contribution`) · planning base 043d3d59e ·
umbrella plan, with PR 1 in detail (§7) · revised after the architect's review of fe3f7164 (§10.1)

Words used here are the specifications': *min-content contribution*, *max-content contribution*, *outer size*,
*atomic inline*, *shrink-to-fit*. "The measure" means the code that returns the two contributions of a box.
"Read" marks a fact taken from the source at the planning base. "Measured" marks a number someone ran; its
source is named. Nothing was run for this memo.

## §1. Purpose and order

Every formatting context needs the min-content and max-content contributions of the boxes inside it. Today
each one gets them its own way, and several get them wrong:

- Block and inline content: `compute_intrinsic_sizes` in crates/layout/elidex-layout-block/src/intrinsic/mod.rs
  walks the tree, but its inline part counts text only.
- Floats and absolutely positioned boxes: a second recursive walk, `max_content_width` in
  crates/layout/elidex-layout-block/src/block/children/helpers.rs. It has no min-content.
- Grid tracks, flex items and table columns during layout: each lays the child out at 1px and at a large width
  and reads the box that comes back. A child with `width: auto` fills what it is given, so the large probe
  returns the probe.
- Tables have a third walk, `compute_table_intrinsic`, used only for `inline-table` and for tables as items.

The goal is one measure: one entry that answers "what are the contributions of this box on this axis", one
rule for a box's own sizing properties, one content measure per formatting context, and one shrink-to-fit
function. Every caller in §4 uses it, and the other measures are deleted (§5.3).

The program is seven units. PR 1 to PR 5 keep the numbers of PM 2074, so earlier records that say "PR 2"
still mean the tables. The two units added by PM 2107 have names, not numbers: **the entry PR** and **the
text-item PR**. No other name is used for a unit in this memo.

| Order | Unit | Rows (§4) |
|---|---|---|
| 1 | **PR 1**: the box rule, and atomic inlines in the inline measure | 10, B |
| 2 | **The entry PR**: the measure entry handed down beside the layout entry; no change of behaviour (§5.2) | none |
| 3 | **PR 2**: tables | 6, 11, T, T2 |
| 4 | **PR 3**: floats and absolutely positioned boxes | 9 |
| 5 | **PR 4**: grid | 1, 2, 5, G, 3/4 |
| 6 | **PR 5**: flex | 7, F, and the measure side of F1 (§6.4) |
| 7 | **The text-item PR**: direct text in a grid or flex container | 8, F1 |

Inside the program, PR 1 comes first, the entry PR second, and PR 2 to PR 5 each need only those two. The
order 2 → 3 → 4 → 5 is by what pages show, not by data; each starts when its predecessors outside the program
are in (§6.1). Before PR 1 come two pieces of work that are not this program's: L1's first font PR and inline
images (PM 2103, 2104; §6.1). Each unit gets its own plan and its own `/elidex-plan-review` before code,
except PR 1, whose plan is §7 of this memo.

## §2. Coupled invariants

- **A — Same boxes.** The measure counts the boxes layout places, and no others: the same child list, after
  the same fixup, with the same exclusions (`display: none`, out-of-flow boxes, white space that collapses away).
  It takes each box for the same kind of formatting context as layout does (§5.2).
- **B — Box rule.** A contribution is the box's outer size. It honours the box's own `width`, `min-width`,
  `max-width` and `box-sizing`; auto margins count as zero; cyclic percentages follow CSS Sizing 3 §5.2.1.
- **C — Axis.** A contribution is on the inline axis of the container that asks. A child in an orthogonal
  flow gives its block extent.
- **D — Breaking.** Min-content takes every soft wrap opportunity layout would take; max-content takes none
  but forced breaks.
- **E — Fit.** Shrink-to-fit is min(max(min-content, available), max-content), computed by one function for
  every caller that fits.
- **F — Cost.** The measure does not run layout, except for an orthogonal child, and the work per layout pass
  is bounded (§9).

| Pair | Required intersection |
|---|---|
| A × B | A box that layout sizes from a property (an image with `width: 20px`) contributes that size, not its content or natural size. A box layout does not place contributes nothing, whatever its properties. |
| A × C | The child list is the flat tree with `contents` elements replaced by their children, read the same way on both axes. An orthogonal child is still one box of the list. |
| A × D | The measure reads the item list layout packs (`collect_inline_items`), so a break opportunity exists in the measure exactly where an item boundary exists in layout. An atomic is one item in both. |
| A × E | The box whose width is fitted is the box that is then laid out. Fixup that changes the child list (CSS Tables 3 §2.2.1) runs before the measure, or the first layout and the second differ (`#11-intrinsic-measured-before-table-fixup`). |
| A × F | Counting the same boxes must not need a layout of them. Where the list depends on layout state (fixup, blockified styles), that state is settled before measuring, not by measuring. |
| B × C | Sizing properties are physical (`width`, `height`). The rule picks the pair on the asking axis; for an orthogonal child the block extent comes from a layout at its max-content inline size. |
| B × D | A box's min-content contribution is floored by its own minimum size and capped by its maximum size in that axis; breaking inside it cannot go below the floor. |
| B × E | The fit of an auto-width box uses the content-box range, then the box's min and max sizes clamp the result. Edges are added once, by the box rule, not again by the caller. |
| C × D | Break opportunities are taken along the inline axis of the inline formatting context that holds the text, also when that context is vertical. |
| C × E | The available size in a fit is on the fitted box's own inline axis. In a vertical box this is the available height. |
| D × E | When the available size is below min-content the fitted box overflows its container rather than breaking further. Only a measure with a min-content gives this floor. |
| B × F | The box rule reads styles and natural sizes only. It never lays out to learn a size a property already states. |
| C × F | The orthogonal case is the one place the measure calls layout. It is one probe per orthogonal child, with `is_probe` set, and it counts in §9's bound. |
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
| CSS SIZING 3 §5.2.1 Intrinsic Contributions of Percentage-Sized Boxes | rules 1 to 4 | replaced / non-replaced × min / max × preferred, max, min size, margin, padding | box rule (PR 1) | ✓ | yes |
| CSS SIZING 3 §5.2.2 Compressible Replaced Elements | which form controls count as replaced for rule 3 | controls with a `FormControlState` | box rule (PR 1); the list itself is IBP-classify's | ✗ | yes |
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
| CSS WRITING MODES 4 §7.3 Orthogonal Flows | block extent of an orthogonal child | same or orthogonal | `intrinsic_on_parent_axis` | ✓ | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | white space between table parts generates no box; fixup before sizes | row 6; BF-2 | `compute_table_intrinsic`; fixup entry (BF-2) | ✗ | yes |
| CSS TABLES 3 §3.1 Core layout principles | a table does not fill its containing block; auto margins centre it | PR 2 | `layout_table` | ✗ | yes |
| CSS TABLES 3 §3.8.2 Computing Cell Measures | cell intrinsic offsets; total horizontal border spacing | separated; collapsed | column measure (PR 2) | ✓ | yes |
| CSS TABLES 3 §3.8.3 Computing Column Measures | span 1, then span N; `col` and `colgroup` widths; fixed mode | all | column measure (PR 2) | ✓ | yes |
| CSS TABLES 3 §3.9.1 Computing the table width | CAPMIN, GRIDMIN, GRIDMAX, used min-width, used width | `width: auto`; other | `layout_table` (PR 2) | ✓ | yes |
| CSS TABLES 3 §3.9.3 Distribution algorithm | columns share the assignable width by their measures | reads the PR 2 measure; the algorithm itself is not rewritten here | `auto_column_widths` | ✗ | yes |
| CSS FLEXBOX 1 §4 Flex Items | a child text sequence is an anonymous flex item; white space only is not rendered | row F1 (the text-item PR; PR 5 for the measure side, §6.4) | `collect_flex_items` | ✗ | yes |
| CSS FLEXBOX 1 §4.5 Automatic Minimum Size of Flex Items | content size suggestion is a min-content size | PR 5 | `compute_automatic_minimum` | ✗ | yes |
| CSS FLEXBOX 1 §9.9.1 Flex Container Intrinsic Main Sizes | container sizes from item contributions | §9.9.1.1 taken; §9.9.1.2 not taken (§10.1 D8); §9.9.1.3 for multi-line min-content | `compute_flex_intrinsic` (PR 5) | ✗ | yes |
| CSS FLEXBOX 1 §9.9.3 Flex Item Intrinsic Size Contributions | item contribution | PR 5 | `collect_child_intrinsic_sizes` | ✗ | yes |
| CSS GRID 2 §6 Grid Items | a child text sequence is an anonymous grid item | row 8 (the text-item PR) | `collect_grid_items` | ✗ | yes |
| CSS GRID 2 §7.1 The Explicit Grid | tracks from `grid-template-areas` count | row 1 (PR 4) | `compute_grid_intrinsic`, `layout_grid` | ✗ | yes |
| CSS GRID 2 §12.5 Resolve Intrinsic Track Sizes | item contributions size tracks | PR 4 | `measure_item_content`, `build_contributions` | ✗ | yes |
| CSS GRID 2 §12.7 Expand Flexible Tracks | used flex fraction with indefinite free space | row 2 (PR 4) | `compute_grid_intrinsic` | ✗ | yes |
| CSS GAPS 1 §2.1 Row and Column Gutters: the row-gap and column-gap properties | which gap lies on which axis | row 7 (PR 5) | `layout_flex` | ✗ | yes |

The breadth is that of the whole program. PR 1 touches the first six rows, the two CSS Text 3 §5.5 and §4.1.1
rows, CSS Display 3 §2.5 and CSS Writing Modes 4 §7.3. The CSS Display 3 §A row is the inline-images
work's; PR 1 only reads its result. The entry PR touches no row: it changes no behaviour.
The preflight's split verdict is met by the split into seven units (§1). PR 1 alone is ten rows over four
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
| 6 | White space in a row counts as a column | `compute_table_intrinsic` (elidex-layout-block/src/intrinsic/table.rs) | 30px cell, spacing 8: 30/30 without leading white space, 38/38 with (measured) | The same value both ways. CSS Tables 3 §2.2.1. The unlanded branch `layout-table-track-boxes` already filters these children here (read at 704a6e676) | 2 |
| 11 | The two outer spacing edges are missing | `compute_table_intrinsic` | 60px cell, spacing 10: 60/60 (measured, bcd12247) | 80/80. CSS Tables 3 §3.8.2: spacing "times one plus the number of columns" | 2 |
| T | An auto-width table fills its containing block; columns share space without regard to content; `margin: auto` does not centre it | `layout_table` → `resolve_content_width`, `compute_column_widths` (elidex-layout-table/src/helpers.rs) | Columns "one"/"three" and "two"/"four": 501 and 501 (measured at cf5475122, handoff/layout/auto-width-table-scope.md) | max(min(GRIDMAX, containing block width), used min-width), CSS Tables 3 §3.9.1; centring, §3.1 and CSS2 §10.3.3 | 2 |
| T2 | `compute_table_intrinsic` is a second column measure: no `rowspan`, no `col` widths, no captions, a spanning cell split equally | `compute_table_intrinsic` | (read) | One measure, CSS Tables 3 §3.8.3 | 2 |
| 9 | Floats and absolutely positioned boxes use a second walk with no min-content; it reads physical `width` in every writing mode and knows nothing of flex, grid or table content | `layout_float`; `layout_absolutely_positioned` → `shrink_to_fit_width` (elidex-layout-block/src/positioned/constraints.rs) → `max_content_width` | An empty grid with tracks, floated or absolutely positioned: 0×43 (measured). Fit is min(preferred, available) (read) | 57×43; min(max(min-content, available), max-content), CSS2 §10.3.5 and §10.3.7 | 3 |
| 8 | Direct text in a grid container is not an item | `collect_grid_items` (elidex-layout-grid/src/helpers.rs) | "Hello": 0/0; the block control gives 35.546875 (measured) | The text width. CSS Grid 2 §6 | text-item |
| 1 | Tracks named only by `grid-template-areas` are not counted | `compute_grid_intrinsic` (elidex-layout-grid/src/helpers.rs), `layout_grid` (elidex-layout-grid/src/lib.rs) | Nested empty grid with two areas: 0×0 (measured) | 57×43. CSS Grid 2 §7.1 | 4 |
| 2 | An empty `fr` track is unbounded as soon as another track holds an item | `compute_grid_intrinsic` | 30px + 7px gap + empty 1fr: width 100, contributions 37/∞ (measured) | 37, 37/37. CSS Grid 2 §12.7, indefinite free space | 4 |
| 5 | A vertical grid's used width escapes `min-width` / `max-width` | `layout_grid` | 43×57, 43×57, 90×57 (measured) | 80×57, 25×57, 25×57. CSS2 §10.4. Not a measure defect; it is in the slot and in the same function | 4 |
| G | Grid track sizing measures items by two layouts, at 1px and at the container width | `measure_item_content` (elidex-layout-grid/src/helpers.rs) | An auto-width block item reports the probe width as its max-content (read) | The item's contributions from the one measure. CSS Grid 2 §12.5 | 4 |
| 7 | In a vertical flex container the row gap and column gap are exchanged at placement | `layout_flex` (elidex-layout-flex/src/lib.rs) | Two 20px items: 19 / 7 (measured) | 7 / 19. CSS Gaps 1 §2.1. Not a measure defect; in the slot | 5 |
| F1 | Direct text in a flex container is measured but not laid out | `collect_flex_items` (elidex-layout-flex/src/helpers.rs) skips a child without a style; `collect_child_intrinsic_sizes` counts it | (read; no measurement) | An anonymous flex item, CSS Flexbox 1 §4 | text-item; until then PR 5 stops the measure counting it (§6.4) |
| F | Flex measures items by layout: base size at 1e6 or the container width, automatic minimum at 1px | `collect_flex_items`, `compute_automatic_minimum` | (read) | The item's contributions from the one measure. CSS Flexbox 1 §4.5, §9.9.3 | 5 |
| 3, 4 | Content heights of a vertical grid differed from the expected values on both commits compared | `layout_grid` | Finding 4's height became 57 at the fix (handoff/codex-lanes/l1/pr-ga-pm1156-sites.md). The state on main is not measured | Re-measure before PR 4's plan (§10.2 D9) | 4 |

Three further defects that the rows meet but this program does not own:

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
  keeps it (§5.2); §10.2 D15.

## §5. The one measure

### §5.1 Parts

1. **Entry.** `compute_intrinsic_sizes(dom, entity, env, …)` returns the border-box min-content and max-content
   inline sizes of a box. `intrinsic_on_parent_axis` turns that into the size on the asking container's axis
   (invariant C). A new function beside them adds the margins on that axis and is the one thing callers use
   for a child: block children, flex items, grid items and atomic inlines (today three callers add the margins
   by hand).
2. **Box rule** (invariant B), applied in the entry before and after the content measure: replaced size or
   preferred size if the property states one; otherwise the content measure; then the minimum and maximum
   sizes; then padding and border.
3. **Content measure**, one per formatting context, chosen by the one classification of §5.2: block (max of
   children, and the inline measure for inline runs), inline (the item list), flex, grid, table.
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
   `contents` arm both call the block measure, as today. The entry PR does not correct them (§10.2 D15).
2. **One value handed down.** Today `ChildLayoutFn` (elidex-layout-block/src/lib.rs) travels two ways: as
   a parameter of every layout function and as the field `layout_child` of `LayoutEnv`. The entry PR replaces
   the type by one `Copy` value that holds both entries, built in one place in the orchestrator:
   - the layout of a child, today's `dispatch_layout_child`:
     `fn(&mut EcsDom, Entity, &LayoutInput<'_>) -> LayoutOutcome`;
   - the measure of a box, the orchestrator's `compute_intrinsic_sizes`
     (crates/layout/elidex-layout/src/intrinsic/mod.rs): `fn(&mut EcsDom, Entity, &LayoutEnv<'_>) -> IntrinsicSizes`.

   Everything that took `ChildLayoutFn` takes that value. The measure entry is never a second argument.
   `GridIntrinsicFn` and its parameter on every function of the measure go, also on `intrinsic_contribution`
   (§7.1(b)). `layout_block_only`, which tests in elidex-layout-block pass as `layout_child`, gets a matching
   value with a block-only measure. The names of the enum and of the value are the entry PR's plan's.
3. **Seats.** The orchestrator holds the classification, both `match`es and the value. elidex-layout-block
   keeps the box rule and the block and inline measures; the orchestrator's measure entry applies the box
   rule around its `match`. The grid measure (`compute_grid_intrinsic`) is called from the `match` directly.
   The table and flex measures stay in elidex-layout-block for now and are called from the `match`; PR 2 and
   PR 5 move them to their crates. After PR 5 each formatting-context crate owns its layout and its content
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

PR 1 does not need this: it stays inside elidex-layout-block and keeps the pointer.

### §5.3 What each unit deletes

| Unit | Deleted | Left after it |
|---|---|---|
| PR 1 | `min_content_inline_size` and `max_content_inline_size` as two passes (one function returns both, §7.1(c)); `explicit_intrinsic` (replaced by the box rule); the hand-written margin additions in `compute_block_intrinsic`, `collect_child_intrinsic_sizes` and `compute_grid_intrinsic` | `max_content_width` still walks for floats and absolutely positioned boxes, and passes "atomics count zero" to the inline measure, as today |
| Entry PR | `GridIntrinsicFn` and its parameter; `ChildLayoutFn` as a separate parameter and field; the `match` on `display` in `compute_intrinsic_sizes` of elidex-layout-block (§5.2) | The table and flex measures are still in elidex-layout-block |
| PR 2 | `compute_table_intrinsic` and its file; the two probe layouts per cell in `compute_column_widths` | Nothing for tables |
| PR 3 | `max_content_width`; `shrink_to_fit_width` in positioned/constraints.rs (the second function of that name); the inline min(preferred, available) in `layout_float` | Nothing for floats and positioned boxes |
| PR 4 | The two probe layouts in `measure_item_content` and the style save and restore around them | Direct text is still no grid item (row 8) |
| PR 5 | The probe layouts in `collect_flex_items` and `compute_automatic_minimum`; the text branch and the separate child walk of `collect_child_intrinsic_sizes` (§6.4); `compute_flex_intrinsic` leaves elidex-layout-block for the flex crate | No second measure anywhere. Direct text is still no flex item (row F1) |
| Text-item PR | The two places that skip a child without a style: in `collect_grid_items` and in `collect_flex_items` | Nothing |

After PR 5, and still after the text-item PR, a search for `LayoutInput::probe` under crates/layout/ finds
only: the orthogonal case in
`intrinsic_on_parent_axis`, layout passes that need a box (flex cross size, grid item placement, positioned
layout, table cell layout) and multicol balancing. Each unit's plan lists the remaining call sites and says
which of these each one is.

## §6. Units, order and edges

### §6.1 Units

| Unit | Deliverable | Why here | Waits for |
|---|---|---|---|
| PR 1 | Box rule; atomic inlines count in the inline measure (rows 10, B) | PM 2074. Every later unit calls it: a cell, an item or a float that holds an image or a button | L1's first font PR; inline images, as far as facts 2 and 3 below (PM 2103, 2104) |
| Entry PR | The measure entry handed down beside the layout entry, over one classification (§5.2). No change of behaviour | PM 2107. PR 3 needs this entry and not the tables, so it must not wait for PR 2's predecessors | PR 1; L1's positioning PR (same functions, §6.2) |
| PR 2 | One column measure; CSS Tables 3 §3.9.1; centring (rows 6, 11, T, T2) | PM 2074 | the entry PR; `layout-table-track-boxes`, then BF-2, then BF-3 (§10.1 D10); L1's positioning PR |
| PR 3 | Floats and absolutely positioned boxes fit with the one measure (row 9) | Shrink-to-fit floats and positioned menus are on most pages; today they are too narrow whenever they hold anything but text | the entry PR; L1's positioning PR and its follow-ups (§10.2 D13) |
| PR 4 | Grid: items measured, not probed; area tracks; empty `fr`; vertical limits (rows 1, 2, 5, G, 3/4) | Pages show grid less often than floats | the entry PR (by order, not by need: the grid crate reaches the measure today); L1's positioning PR; BX-2b; the measurement of §10.2 D9 |
| PR 5 | Flex: items measured, not probed; one item list for layout and the measure; gaps (rows 7, F, and the measure side of F1) | The flex measure was corrected in PR-GA and is the least wrong today | the entry PR; L1's positioning PR |
| Text-item PR | The anonymous item for a run of direct text in a grid or flex container (rows 8, F1) | It is the only unit that needs a box no DOM node has (§10.1 D7) | BX-2c; PR 4 and PR 5 (§6.4) |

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

The inline-images note proposes three PRs: II-0 gives fact 3, II-1 gives fact 2, II-2 is baseline alignment.
That split is proposed, not decided (§10.2 D18). PR 1 needs facts 2 and 3 from whichever PRs carry them. It
does not need baseline alignment: that moves items on the block axis of the line and leaves their inline
sizes alone.

The Layout lane's order is BF-1, table text, inline images, the nowrap fix if it is small (§10.1 D6), then
PR 1 (PM 2104). L1's font PR comes after BF-1 and table text and before PR 1 (PM 2103). BF-1 and table text
were not read for this memo, and no shared function with PR 1 is claimed for them.

### §6.2 Edges to L1's open work

Read from handoff/codex-lanes/l1/ssot.md (top block) and from the branches themselves.

| L1 work | What it touches (read from the branch, unless said) | Our units in the same functions | Order |
|---|---|---|---|
| First font PR (`#11-text-no-per-character-font-selection`) | inline/collect.rs, styled_run.rs, measure.rs, mod.rs and pack (from PM 2103; the branch was not read) | PR 1: inline/measure.rs, and it reads the item list | L1's PR lands first; PR 1 starts from a main that has it (§7.1(c), §7.8) |
| Positioning, branch `l1-document-positioned-layout` at b27f7932 (`#11-fixed-element-without-layout-box`) | `layout_table` (four hunks), `dispatch_layout_child`, `dispatch_inner`, `layout_root`, `layout_block_inner`, `layout_positioned_children`, `layout_flex` and `layout_grid` in their lib.rs | PR 1: none. Entry PR: `dispatch_inner`, `dispatch_layout_child`, and the `layout_child` parameter of every layout function in that list. PR 2: `layout_table`. PR 3: positioned layout. PR 4: `layout_grid`. PR 5: `layout_flex` | L1's PR lands first; the entry PR and PR 2 to PR 5 start from a main that has it |
| The five positioning follow-ups (SSoT line 1) | Not listed in the top block | Unknown; PR 3 is the likely meeting point | Question for the PM before PR 3's plan (§10.2 D13) |
| BX-0, branch `layout-rc-bx0-plan` at 350c393c | No file under crates/layout/. It adds a ratchet over readers of layout boxes and render constructs, with allowlists | None in the same functions. A unit of ours that adds a reader of `LayoutBox`, or a component that rendering writes (§9, point 4), must add its census row once BX-0 is in | PR 1 adds neither (§7.6). Checked again in each later plan |
| BF-3 (`collect_col_info`), BF-4 (`collect_row_group_infos`), BF-5 (`is_cell_empty`), written by L1 | Table structure readers in elidex-layout-table | PR 2 reads `col` widths through `collect_col_info` | PR 2 after BF-3; no shared function with BF-4 and BF-5 |
| Screen layout publication (plan 2091) | `layout_root` and the publication of boxes | None | None |

The entry PR changes the signature of every function that takes `ChildLayoutFn`, in every layout crate. It
is small in logic and wide in lines, so it meets every open branch that edits those functions; when it lands
is the PM's (§10.2 D16).

### §6.3 Edges inside the Layout lane

- **The line-box memo's min-content prerequisite PR** (docs/plans/2026-08-line-box-decorated-inline-content.md,
  §8) owns the segmentation and the trimming of both inline passes: joining across items, UAX #14 breaks,
  trailing spaces. It edits the same file as PR 1. PR 1 lands first (§10.1 D3): it adds the atomic term only
  and keeps the segmentation it finds, so the prerequisite can replace the segmentation under it. Row 10 is
  the defect of `#11-inline-atomic-intrinsic-contribution`, and PR 1 closes that slot. The line-box memo
  still states the other order; its sentences are corrected in that memo, not here.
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
  every auto-width table depend on the measure, so BF-2 lands before PR 2.
- **BX-2b** removes the blockify write in `collect_grid_items` and the style save and restore. PR 4 deletes
  the probes those protect. BX-2b first.
- **BX-2c** supplies the box relation that carries a box with no DOM node
  (docs/plans/2026-12-render-constructs-out-of-dom-tree.md). The text-item PR waits for it, and only that
  unit does (§6.4). Its producer is the third maker of box-only entities, after generated content (BX-3)
  and table fixup (BX-4). It goes through the box crate's one creating entry (BX-1's rule), Layout adds it
  to the list in the render-constructs umbrella, and it must keep that program's landing condition C4: a
  paint-only pass delivers no event to the dispatcher's entry. These three points are from the architect's
  review; the render-constructs memo was not read for this revision.
- **`layout-table-track-boxes`** (unlanded, ours) edits `compute_table_intrinsic`, `compute_column_widths`
  and `layout_table`. PR 2 starts from a main that has it.
- **P-A / P-B** (docs/plans/2026-11-page-source-cursor.md) consume these values for fragmentation. The cases
  of handoff/codex-lanes/l1/gate45-d35344c4.md, findings 5 to 10, are their cells; finding 10 is row 10's.

### §6.4 Direct text, and what PR 4 and PR 5 do without it

Rows 8 and F1 need an anonymous item, and so a box that no DOM node has. That box waits for BX-2c. The
question is whether the rest of the grid and flex work can close before it. Read at the planning base:

- **Grid closes.** `collect_grid_items` is the one item list, read by `layout_grid` and by
  `compute_grid_intrinsic`, and it skips a child without a style. So direct text is in neither today: wrong
  (row 8), but layout and the measure agree. Rows 1, 2 and 5 are about tracks and the container's own
  limits; row G replaces the probes of element items. None of them reads or makes a box for text. Rows 3
  and 4 are unmeasured on main (§10.2 D9); nothing read suggests they need a text item, and if the
  measurement shows that one does, that row moves to the text-item PR.
- **Flex closes, with one change to the measure.** Flex has two child walks. `collect_flex_items` skips a
  child without a style; `collect_child_intrinsic_sizes` (elidex-layout-block/src/intrinsic/block.rs)
  counts a run of text nodes as an item. Row 7 is placement only. Row F gives layout and the measure the
  same contribution per item, which is only sound if they hold the same items. So PR 5 makes the flex
  measure read the item list flex layout reads, and the second walk goes, with its text branch.

**F1 between PR 5 and the text-item PR.** After PR 5 direct text in a flex container counts in neither
layout nor the measure, as in grid. A flex container whose only content is direct text then measures 0
where it measures the text width today. The text has no box and is not painted before or after. The reasons
for this side: invariant A (count what layout places); a container should not keep room for content that is
never shown; and with one list, the text-item PR adds the item once and layout and the measure change
together. Keeping the text branch instead would keep a second child walk alive for one case. PR 5 pins the
state with a control test (direct text: 0 in the measure, no box), which the text-item PR turns.

**The text-item PR.** One producer, used by both containers, makes one anonymous item for each run of
direct text that is not white space only (CSS Flexbox 1 §4, CSS Grid 2 §6). The box relation of BX-2c
carries its box; no node is added to the DOM tree. Both item lists gain the item, and its contribution is
the inline measure over the run (§7.1(c)). It comes after PR 4 and PR 5 by choice, not by data: the item
then enters one list per container and is measured without a probe. If BX-2c is in long before PR 5, the
order is the PM's to change (§10.2 D14).

## §7. PR 1 in detail

### §7.1 What changes

All in crates/layout/elidex-layout-block/src/, except one call site in the grid crate and the tests. PR 1
starts from a main that has L1's first font PR and inline images (§6.1); §7.8 lists what is checked on that
main before code.

**(a) The box rule** — intrinsic/mod.rs. `explicit_intrinsic` is replaced by a function that returns the
content-box inline size the box's own properties state, if they state one, for each of the two contributions:

```rust
/// Content-box inline sizes fixed by the box's own properties (CSS Sizing 3 §5.2.1), if any.
fn stated_inline_sizes(dom: &EcsDom, entity: Entity, style: &ComputedStyle) -> Option<IntrinsicSizes>
```

| Box | Preferred inline size | min-content | max-content | Rule |
|---|---|---|---|---|
| replaced | auto, or a length | what layout's replaced sizing gives with no percentage reference: `resolve_replaced_width`, then `resolve_replaced_height` when the inline axis is vertical (natural size, a set length, or the other axis through the ratio) | the same | CSS2 §10.3.2, as layout applies it in `layout_block_inner` |
| replaced | a percentage | 0 | as if auto | §5.2.1 rules 3 and 2 |
| not replaced | a length | the length, less padding and border under `box-sizing: border-box` | the same | as today |
| not replaced | auto or a percentage | none: the content measure decides | none | §5.2.1 rule 1 |

"Replaced" is what layout sizes as replaced: `replaced_size` answers (an image with data, a form control with
its state, an iframe). `resolve_replaced_width` and `resolve_replaced_height` become visible to the measure
(`pub(crate)`); they are not changed.

Then, for both kinds, the minimum and maximum sizes clamp each contribution, through a new method on
`AxisSizing` (block/sizing.rs) that differs from `constrained` only in how it reads a percentage:

```rust
/// As `constrained`, for a contribution: a percentage minimum is zero and a percentage maximum is none
/// (CSS Sizing 3 §5.2.1 rules 4 and 1).
pub(crate) fn constrained_contribution(&self, value: f32, pb: f32, replaced: bool) -> f32
```

Padding and border are added last, with percentages resolved against zero (rule 4; `sanitize_padding` does
this today). The clamp applies to the content measure's result too, which is new for every caller: a block
with `min-width: 100px` and short text now contributes 100.

**(b) One contribution function** — intrinsic/mod.rs:

```rust
/// Outer contribution of `child` on its container's inline axis: border box on that axis
/// (`intrinsic_on_parent_axis`) plus the margins on that axis, auto and percentage margins as zero
/// (CSS Sizing 3 §2.2, §5.2.1 rule 4). The max is floored by the min (§2.2).
pub fn intrinsic_contribution(
    dom: &mut EcsDom, child: Entity, container_horizontal: bool,
    env: &LayoutEnv<'_>, grid: GridIntrinsicFn,
) -> IntrinsicSizes
```

`with_inline_margins` moves here from intrinsic/block.rs and becomes private to it. The three places that
call `intrinsic_on_parent_axis` and then add margins by hand call this instead: the block-children loop of
`compute_block_intrinsic`, `collect_child_intrinsic_sizes`, and the `col_contribs` closure of
`compute_grid_intrinsic` (crates/layout/elidex-layout-grid/src/helpers.rs). Their values do not change,
except through (a). Table cells keep `intrinsic_on_parent_axis`: a cell has no margins. The `grid`
parameter is today's pointer; the entry PR removes it (§5.2).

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
- **One new parameter**, the contribution of an atomic:

```rust
/// Min-content and max-content inline sizes of an inline formatting context's content.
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

The result's max is floored by its min, and both by zero. The item list owns its data, so `dom` is free for
the `atomic` call between items. An inline `<img>` needs no row of its own: after inline images it is an
`InlineItem::Atomic` like any other, and the box rule of (a) gives its size.

**(d) Callers.** `compute_block_intrinsic` (both branches) and the text branch of
`collect_child_intrinsic_sizes` call (c) with
`|dom, e| intrinsic_contribution(dom, e, horizontal, &env.deeper(), grid)`, where `horizontal` is the writing
mode of the element that holds the inline content. `max_content_width` (floats and positioned boxes) calls (c)
with a closure that returns zero and keeps its slot comment: it has neither the environment nor the grid
pointer, and PR 3 deletes it. So a float or an absolutely positioned box whose only content is an image
or an `inline-block` stays 0 wide until PR 3, also after inline images make the image visible (§10.2 D17).
The doc comments in measure.rs that say atomics contribute zero go, and so does
the slot comment in `compute_block_intrinsic`.

### §7.2 Recursion and depth

An atomic's contribution is `compute_intrinsic_sizes` on the atomic with `env.deeper()`, the same step a
block child takes. `compute_intrinsic_sizes` and `intrinsic_on_parent_axis` return zero at
`MAX_LAYOUT_DEPTH`; nothing new is needed. Inline elements between the container and the atomic do not add
depth to `env`: `collect_inline_items_inner` has its own counter with the same limit, and at the limit it
stops collecting, so the atomic is then absent from the measure and from layout alike.

The measure of an atomic does not run layout, with one exception that exists today: an atomic in an
orthogonal flow is laid out once, as a probe, at its max-content inline size (`intrinsic_on_parent_axis`).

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

When the min-content prerequisite PR (§6.3) joins text across items, the atomic must stay a boundary. That
guard is that memo's cell 25f; PR 1's test of `a`, a zero-width atomic and `b` (§7.7, case 12) gives it a
base that is already green.

### §7.4 White space

PR 1 changes no white-space handling. `collapse_inline_whitespace` already treats an atomic as content: a
collapsible space after it is kept, and leading white space before the first item collapses away. So for two
atomics with a space between them, max-content is the two contributions plus one space, and min-content is
the larger contribution (a space-only run has no word).

A collapsible space at the end of the content, also after an atomic, is added to max-content but hangs in
layout. That over-count exists today for text and is the min-content prerequisite PR's (its instance 5). PR 1
does not widen the class; §7.7 has no case with trailing white space, and the prerequisite's plan takes the
atomic variant.

### §7.5 Writing modes

The inline measure works on the inline axis of the element that holds the inline content. Layout, for a
vertical inline formatting context, takes the atomic's physical height as its inline size
(`layout_atomic_items`). `intrinsic_contribution` with `container_horizontal = false` gives the same: for an
atomic in the same orientation, its own inline sizes (the box rule reads `height`, `min-height`,
`max-height`) plus top and bottom margins; for an orthogonal atomic, its block extent.

For an orthogonal atomic with auto sizes the probe's inline size (its max-content) and the size layout gives
it (from the available space, CSS Writing Modes 4 §7.3.1) can differ. This holds today for orthogonal block
children and is not changed here; PR 1 pins the fixed-size case only (§7.7, case 9).

### §7.6 Percentage sizes

| On the atomic | min-content | max-content | Rule (CSS Sizing 3 §5.2.1) |
|---|---|---|---|
| `width` percentage, not replaced | as auto | as auto | 1 |
| `width` percentage, replaced | 0 | as auto | 3, 2 |
| `max-width` percentage | none (replaced: 0 for min-content) | none | 1, 2, 3 |
| `min-width` percentage | 0 | 0 | 4 |
| margin or padding percentage | 0 | 0 | 4 |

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
| 7 | §7.6's table, one case per row | as the table | 0, or the content |
| 8 ≡ | A button and a text input (`FormControlState`), `inline-block` by UA rule | the size `form_intrinsic_size` gives, plus edges | 0 / 0 |
| 9 ≡ | Vertical container with a 40×20 `inline-block`; horizontal container with a `vertical-rl` 40×20 `inline-block` | 20 plus vertical margins; 40 | 0 |
| 10 ≡ | An `inline-block` inside a `span` inside an `inline-block` | the inner size, at both levels | 0 |
| 11 | Atomic with `position: absolute`; with `display: none`; with `position: relative` | 0; 0; counted | 0; 0; 0 |
| 12 | `a`, an `inline-block` of width 0, `b` | min = max of the two letters, not their sum | the same (guard) |
| 13 | Two 30px `inline-block`s with a space between | min 30; max 60 plus one space | 0; one space |
| 14 | An inline table cell, a flex item and a grid item that each hold only an `<img>` with no `display` set | the image width | 0 |
| 15 ≡ | An `<img>` computing to `display: inline`, natural 60×30; the same with `width: 20px` | 60 / 60; 20 / 20 | 0 / 0, with its box on the line at 60 and at 20 |
| 16 | A float and an absolutely positioned box, each holding one `inline-block`; each holding one `<img>` | unchanged by PR 1: content width 0 (control; PR 3 turns it) | the same |
| 17 | `inline-block`s nested 12 deep: calls of the inline measure during one layout | at most 78, §9 | 0 nested calls |
| 18 ≡ | An `<iframe>` computing to `display: inline`, no size set | the size `replaced_size` gives for it, in both | 0 / 0, with its box on the line |
| 19 | Only if the nowrap fix is on main (§7.3): two 30px `inline-block`s with a space between, under `white-space: nowrap` | min = max = 60 plus one space | min 0 |

Case 15 was a control at the first version of this memo (0 / 0 and no box). Inline images give the element
its box before PR 1, so the case is now red before PR 1 and green after. Cases 15 and 18 depend on fact 2 of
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
| The "Before PR 1" column, by running the new tests on that main | The column is corrected in the PR's description; a case that is already green becomes a guard |

## §8. PR 2 and PR 5 in outline

Their own plans follow; this fixes only what the umbrella must.

**PR 2.** The measure entry is already handed down (the entry PR), so the table crate can own its measure
and call the entry for a cell. One column measure in the table crate,
following CSS Tables 3 §3.8.2 and §3.8.3: cell contributions from the entry of §5 (no probe layouts), spans
taken in increasing order, `col` and `colgroup` widths, cell intrinsic offsets for both border models, and
the total horizontal border spacing with both outer edges. `layout_table` and the table content measure both
read it, so a table and an `inline-table` with the same content have the same columns. Then §3.9.1 for the
used width (CAPMIN from the captions' contributions), and auto margins centred as §3.1 says. The distribution
of §3.9.3 reads the new measures and is otherwise left alone. Axes for its edge matrix: measure (cell, span,
`col`, caption, percentage) × writing mode × border model × fit target (none, shrink, grid area).

**PR 5.** The flex container's intrinsic main sizes follow CSS Flexbox 1 §9.9.1.1 (§10.1 D8); §9.9.1.2 is
not built. PR 5's plan names its supported-surface tests, and they include the two cases §9.9.1.1 says the
algorithm is designed for: all items inflexible (the sum of their flex base sizes), and all items flexible
with flex factors of 1 or more (the sum of their max-content contributions). At the exit gate's site
check (G3), a difference in appearance whose only cause is §9.9.1.1 against §9.9.1.2 is not counted as
a problem: G3's rule is that the specification and the principles decide what a problem is. PR 5 also
carries the item-list change and the control test of §6.4.

## §9. Cost

Where it could grow:

- **Nested atomics.** Before PR 1 an atomic ends the measure's recursion (it counts zero). After it, the
  measure of a box walks the whole inline subtree, and layout asks again at every auto-width atomic on the way
  down. For atomics nested d deep that is d(d+1)/2 inline measures: 78 at depth 12, about 500 000 at the depth
  limit of 1000. Block children already behave this way today.
- **Orthogonal children.** Each is one probe layout inside the measure, and that layout measures again.
- **Scroll containers** are laid out twice by `dispatch_layout_child` (once to find the scroll frame). Nested
  k deep that is 2^k layouts today; any measure inside them is repeated as often.
- **Tables, flex and grid** today lay each cell or item out two more times to measure it; a table nested d
  deep costs 3^d cell layouts. PR 2, 4 and 5 replace those layouts by one measure each, so they lower the
  cost.

What keeps it bounded:

1. The measure never lays out, except for an orthogonal child. PR 1 adds no layout call.
2. The depth limit, as today.
3. A count test per PR (§7.7 case 17 for PR 1; nested tables at depth 4 for PR 2, where the count must fall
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
   - The component is an output of rendering. It gets a row in BX-0's census, and it joins BX-1's closed set
     of components a box-only entity may hold.

## §10. Decisions

The D-numbers are those of the first version of this memo (fe3f7164); none is reused. D14 to D18 are new.

### §10.1 Decided

| # | Decision | Decided | Source |
|---|---|---|---|
| D1 | Where the measure chooses a formatting context, and how elidex-layout-block reaches the table, flex and grid measures | In the orchestrator crate, beside layout's choice. One classification that layout and the measure both match in full; one value handed down that holds the layout entry and the measure entry; the plugin-trait receiver is `#11-layout-model-trait-has-no-measure` (Layout, 2027-02-28). It is a PR of its own after PR 1, with no change of behaviour (§5.2) | Architect's review of fe3f7164, conditions 1 and 2; adopted by PM 2107 |
| D2 | Whether PR 1 carries the box rule (row B) | Yes, one PR, the box rule as its first commit. Without it PR 1 counts a sized image at its natural size, more than layout places | PM 2104 |
| D3 | Order of PR 1 and the line-box memo's min-content prerequisite PR; the fate of `#11-inline-atomic-intrinsic-contribution` | PR 1 first. PR 1 closes that slot as the same defect as row 10. The line-box memo's order text is corrected in that memo (§6.3) | PM 2104 |
| D4 | Whether PR 1 fires the trigger of `#11-button-descendant-layout` ("the next change to replaced sizing") | Not triggered. PR 1 reads `replaced_size` and the two `resolve_replaced_*` functions and changes none of them, nor `is_replaced` | PM 2104 |
| D5 | Keeping contributions for a layout pass | Not now. If the count tests of §9 show a need: a component on the entity, after BX-2b and BF-2, invalidated by the existing rendering-input version and not by a pass number of layout's own, with a BX-0 census row and a place in BX-1's closed set (§9, point 4) | Architect's review, condition 4; adopted by PM 2107 |
| D6 | `white-space: nowrap` is not read by line breaking | Slot `#11-white-space-nowrap-ignored-by-line-breaking` (Layout, 2027-01-15). After inline images and before PR 1 if it is small. Layout and the measure change in one PR (§6.3, §7.3) | PM 2104 |
| D7 | The anonymous item for direct text in a grid or flex container (rows 8, F1) | One producer for both containers, placed by the box relation of BX-2c, not a node added to the tree. Rows 8 and F1 are a unit of their own, the text-item PR; PR 4 and PR 5 do not wait for BX-2c (§6.3, §6.4) | Architect's review, condition 3; adopted by PM 2107. What PR 5 does about F1 until then (§6.4) is this memo's, as that condition asks |
| D8 | Flex container sizes: CSS Flexbox 1 §9.9.1.1 or §9.9.1.2 | §9.9.1.1 in core. §9.9.1.2 is not built now; if it is needed it is compat, behind the flex plugin's gate. The G3 line and the tests are in §8 | Architect's review, condition 5; adopted by PM 2107 |
| D10 | PR 2's predecessors | `layout-table-track-boxes`, then BF-2, then BF-3, then PR 2; L1's positioning PR before PR 2. Since PM 2107 the entry PR is a predecessor too (§6.1) | PM 2104 |
| D11 | Ledger: rows B and F1 had no slot; `#11-auto-width-table-fills-container` was not found in the ledger file by name | Done by the PM | PM 2104 |

### §10.2 Open

| # | Decision | For | Recommendation | Decided by |
|---|---|---|---|---|
| D9 | Rows 3 and 4: are the content heights right on main? | driver | Measure before PR 4's plan (needs a cargo slot). A row that turns out to need a text item moves to the text-item PR (§6.4) | Measurement |
| D12 | Replaced boxes without a natural size (CSS Sizing 3 §5.1: 300×150, or the aspect-ratio rules) | driver | Not in PR 1: `replaced_size` gives every replaced box a size today, and which boxes lack one is IBP-classify's | Scope; the IBP program owns replaced-ness |
| D13 | The five positioning follow-ups of L1: which functions | PM | Ask before PR 3's plan | §6.2 |
| D14 | The text-item PR after PR 5 also if BX-2c lands long before PR 5 | PM | Yes, after PR 4 and PR 5. Earlier is possible: it would then edit both flex child walks, and PR 5 would keep the item | §6.4: by choice, not by data |
| D15 | A multi-column container is measured as a block container, while layout sends it to `layout_multicol` (§4, §5.2) | PM | Register a slot; check the right value against the specification when it is taken. The entry PR keeps today's value and names the slot at the arm | Invariant A; found by reading for the entry PR |
| D16 | When the entry PR lands | PM | After L1's positioning PR, at a time when few branches edit the layout functions' signatures; it changes the `layout_child` parameter everywhere (§6.2) | Same functions as several open branches |
| D17 | From inline images until PR 3, a float or an absolutely positioned box that holds only an image has content width 0, and the image overflows it (§7.1(d)) | PM | No second route in PR 1: `max_content_width` has neither the environment nor the grid pointer, and PR 3 deletes it. Put PR 3 directly after the entry PR, ahead of PR 2 if PR 2's predecessors are not in | One issue, one way; what pages show |
| D18 | The split of inline images into II-0, II-1 and II-2, and where II-2 goes | PM | PR 1 needs facts 2 and 3 of §6.1 only; it has no edge to baseline alignment | handoff/layout/inline-images.md is a proposal |

## §11. What was checked

Brief facts, checked against the source at 043d3d59e:

| Fact | Result |
|---|---|
| `max_content_width` is a second recursive measure, has no min-content, and both of its callers fit as min(preferred, available) | Right. It also reads physical `width` and horizontal edges in every writing mode, ignores margins, and treats a flex, grid or table child as a block |
| `min_content_inline_size` / `max_content_inline_size` count text only | Right |
| Table, flex and grid lay children out at 1px and at a large width; an auto-width block fills it | Right for the table (1 and `f32::MAX / 4`) and for flex (1 for the automatic minimum; 1e6 for `flex-basis: content`). Not exact for the other two large probes: flex with `flex-basis: auto` and grid use the container width, not a large width. The effect is the same |
| `is_atomic_inline` tests the display type only | Right. An `<img>` computing to `inline` gets no item, no box and no place on the line, and neither does an `<iframe>`: ua.rs has no `display` rule for it. Only `input`, `textarea`, `select` and `button` are `inline-block` by UA rule and atomic. The first version of this memo said the same of `iframe`; that was wrong |

Also found: the brief's row table has no row for flex text (F1) or for the box rule (B); the flex measure
that PR-GA corrected counts text that flex layout then drops; the measure and layout choose a formatting
context in two separate `match`es that differ for a multi-column container (§5.2).

Read again for this revision, at fe3f7164 (which holds the planning base): `dispatch_inner`,
`compute_intrinsic_sizes` and the orchestrator's wrapper; `LayoutEnv` and `ChildLayoutFn`; the users of
`LayoutModel`; `collect_grid_items`, `compute_grid_intrinsic`, `collect_flex_items`,
`collect_child_intrinsic_sizes`; `max_content_width`; the UA rule in ua.rs.

Not done: no test was run and no value was measured for this memo; rows 3 and 4 are unmeasured on main; the
five positioning follow-ups were not read; L1's font branch, the inline-images code, BF-1, table text, the
render-constructs memo and dependency-order.md were not read; the entry PR, PR 2 to PR 5 and the text-item
PR have outlines, not plans.
