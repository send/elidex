# The entry PR: one classification, and one value that carries layout and the measure

Layout · PM 2744 (go-ahead), 2107, 2152 · per-PR plan, draft 1, 2026-12-23 · under the umbrella
docs/plans/2026-12-intrinsic-contribution-producer.md ("the intrinsic plan"), §5.2, §6.1, §10.1 D1, D16, D17, D21 ·
base 7326529fc, which has PR 1 (#1159), BF-2 (#1156) and #1166

"Read" marks a fact taken from the source at the base. "Derived" marks one worked out and not run. Nothing is
"measured" here: no cargo command was run. "The measure" is the code that returns min-content and max-content sizes.

## §1. What changes

Today layout picks a box's formatter in one `match` on `display`, the measure picks its own in a second, and the
table-fixup walk repeats layout's in a third. Two function pointers travel separately: `ChildLayoutFn` (layout) and
`GridIntrinsicFn` (the grid measure, because elidex-layout-block cannot call the grid crate). A formatter such as
flex holds the first and not the second, so it can lay an item out but cannot measure it.

After this PR there is one classification with three readers, and one `Copy` value that carries both pointers. No
result changes. PR 5 (flex) can then measure its items.

## §2. Coupled invariants

- **K — One classification.** `display` (with the column properties) is turned into a formatting context in one
  function. Every reader matches on its result, with no wildcard arm.
- **V — One value.** Layout and the measure travel together. No function takes one without the other.
- **N — No change of value.** Every box gets the formatter and the measure it gets today, also where the two differ.
- **S — Seats.** The choice is the orchestrator's (elidex-layout). The box rule, the replaced branch and the depth
  limit stay in elidex-layout-block, in one place each.
- **T — Cost.** The measure takes at most one more indirect call per measured box.

| Pair | Required intersection |
|---|---|
| K × V | The value's measure is the function that matches on the classification, so a box cannot be laid out by one choice and measured by another. |
| K × N | Where layout and the measure differ today, the measure's arm calls what it calls today and says so (§4.2). The classification is shared; the answers are not forced equal. |
| K × S | The classification reads only the style, but it lives in elidex-layout because only that crate can act on every kind. The formatter crates do not see the enum. |
| K × T | The function is one `match` and, for the block family, one `is_multicol` test. Layout runs that test today; the measure does not (§7). |
| V × N | In tests that use block-only layout, the value's measure must be the one those tests reach today (§5.3). |
| V × S | The value's type is defined in elidex-layout-block, which every formatter crate depends on. The production value is built once, in elidex-layout. |
| V × T | `LayoutEnv` grows by one pointer. The functions of the measure lose one parameter. |
| N × S | A replaced box is answered before the pointer is called, as today, so the replaced branch does not move. |
| N × T | None: cost is judged on equal results. |
| S × T | The box rule stays a direct call. Only the choice of the content measure is indirect. |

## §3. Spec coverage map

The PR implements no specification step. The rows name the rules whose dispatch sites move. Numbers and titles are
from `.claude/tools/webref coverage-map`, quoted prose from `.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS DISPLAY 3 §2.2 Inner Display Layout Models: the flow, flow-root, table, flex, grid, and ruby keywords | the inner display type "defines the type of formatting context that lays out its contents (assuming it is a non-replaced element)" | all 20 `Display` values; a replaced box differs (§4.2, difference 3) | the classification; `dispatch_inner`; the content measure | ✓ | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | `contents` generates no box | `contents` (§4.2, difference 2); `none` is filtered before dispatch | the same | ✓ | yes |
| CSS MULTICOL 1 §2 The Multi-Column Model | `column-width` or `column-count` not `auto` makes a multicol container | the five values `is_multicol` accepts (§4.2, difference 1) | the same | ✓ | yes |
| CSS SIZING 3 §5.1 Intrinsic Sizes | content sizes by formatting context | flex, grid, table, block | `content_sizes_of` hands the choice over | ✗ (the values are PR 5, 4 and 2) | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | which parents fixup reaches | as layout dispatches | `dispatch_children` in layout/fixup_walk.rs | ✓ | yes |

**Breadth**: K=4 specs, M=5 entries (verified 2026-12-23 by preflight.py). **Split decision**: the tool recommends a split at K≥4. One PR is right here: this is a
per-PR slice of an umbrella that is already split, and the rows are one dispatch seen from four specifications.
Splitting the walk or the value off would leave two ways to choose a formatting context on main.

### §3.1 User-input touch audit

Page CSS controls `display` and the column properties, as today. No new input is read, no limit changes
(`MAX_LAYOUT_DEPTH` stays checked in the same functions), and the match covers every value, so a page cannot reach
an unhandled case.

## §4. The classification

### §4.1 The function

A new file `formatting.rs` in crates/layout/elidex-layout/src:

```rust
/// The formatting context a box lays its contents out in (CSS Display 3 §2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormattingContext { Contents, Block, Multicol, Flex, Grid, Table }

pub(crate) fn formatting_context(style: &ComputedStyle) -> FormattingContext {
    match style.display {
        Display::Contents => FormattingContext::Contents,
        Display::Flex | Display::InlineFlex => FormattingContext::Flex,
        // Grid and Table likewise; then every other value by name:
        Display::Block | Display::Inline | /* … */ Display::TableColumnGroup => {
            if elidex_plugin::is_multicol(style) { FormattingContext::Multicol } else { FormattingContext::Block }
        }
    }
}
```

`FormattingContext` and `formatting_context` are (NEW). `match` names all 20 values, so a new `Display` value does not
compile until it is placed; a new kind does not compile until every reader has an arm. Readers after the PR:

1. `dispatch_inner` (layout/mod.rs), layout's choice.
2. The content measure (intrinsic/mod.rs of the orchestrator, §5.2).
3. `dispatch_children` (layout/fixup_walk.rs), which boxes the walk visits. BF-2 added this copy after the
   intrinsic plan's §5.2 was written.

Other questions asked of `display` stay where they are: `is_atomic_inline`, `is_block_level`,
`establishes_bfc`, `wraps_misparented_parts`, and "does the root make a box" in `layout_root`.

### §4.2 The table

Each function named is the same before and after the PR. "Block family" values become multicol for **layout** when
`column-count` or `column-width` is set; those rows say "/ multicol". Test names are read, in elidex-layout unless
a crate is given; "—" means no test there pins the row (the new test does, §6).

| `Display` | Kind | Layout runs | The measure runs | Tests today: layout | Tests today: measure |
|---|---|---|---|---|---|
| `Inline` (atomic elements only) | Block | `layout_block_inner` | `compute_block_intrinsic` | — (block crate: `case15_inline_image`) | — (same) |
| `Block` | Block / Multicol | `layout_block_inner` / `layout_multicol` | block / **block** (1) | `nested_divs_position` / `nested_formatters_size_descendants_at_the_assigned_width` | `nested_block_intrinsic` / — |
| `InlineBlock` | Block / Multicol | block / multicol | block / **block** (1) | `case17_one_fit_per_level` / — | `case17_one_fit_per_level` / — |
| `None` | Block | not dispatched from a child list; block if asked | not asked; block if asked | — | — |
| `Flex` | Flex | `layout_flex` | `compute_flex_intrinsic` | `grid_item_is_flex_container` | `flex_row_nowrap_intrinsic` |
| `InlineFlex` | Flex | `layout_flex` | flex | `first_child_dispatch_uses_published_display_through_contents` | `case41_flex_item_margins_counted_once` |
| `ListItem` | Block / Multicol | block / multicol | block / **block** (1) | — | — |
| `Grid` | Grid | `layout_grid` | `compute_grid_intrinsic` | `grid_nested_in_block` | `fit_content_grid_counts_empty_explicit_tracks` |
| `InlineGrid` | Grid | `layout_grid` | grid | `inline_grid_dispatches_to_grid` | `inline_grid_dispatches_to_grid` (its fitted width) |
| `Table` | Table | `layout_table` | `compute_table_intrinsic` | `table_dispatches_to_table_layout` | `colspan_2_intrinsic_distributes` |
| `InlineTable` | Table | `layout_table` | table | `inline_table_of_two_direct_cells_is_as_wide_as_both_in_its_first_layout` | the same |
| `TableCaption` | Block / Multicol | block / multicol | block / **block** (1); the table measure skips captions | `transformed_caption_only_table_owns_absolute_once` / — | — |
| `TableRow` | Block | block, if ever dispatched: `layout_table` dispatches cells and captions only | block, if asked | — | — |
| `TableCell` | Block / Multicol | block / multicol | block / **block** (1) | `table_dispatches_to_table_layout` / — | `colspan_2_intrinsic_distributes` / — |
| `TableRowGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableHeaderGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableFooterGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableColumn` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableColumnGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `Contents` | Contents | no box, zero size | **block** (2) | `a_boxless_dispatch_after_publish_leaves_the_phase_alone` | — |
| any value, **replaced** box | by `display` | the row's formatter; in the block arm the replaced branch of `layout_block_inner` | **the natural size** (3) | `control_that_is_flex` (the walk) | block crate: `case08_form_controls`, `case15_inline_image` |

The rows where layout and the measure differ. Each keeps today's result:

1. **Multicol.** Layout places columns; the measure adds none. Receiver: `#11-multicol-intrinsic-size-as-block`
   (owner PM, 2027-02-28), named in a comment at the measure's arm.
2. **`contents`.** Layout makes no box; the measure would count the children as a block. Nothing asks the measure about such a
   box today: child lists come from `composed_children_flat`, which puts the children in its place, and
   `shrink_to_fit_input` asks for inline-level displays only (read). No wrong value reaches a page, so no slot; the
   arm's comment says this.
3. **A replaced box whose `display` is flex, grid, table or multicol.** `content_sizes_of` answers from
   `replaced_size` before it looks at `display`; `dispatch_inner` looks at `display` only, and `layout_flex`,
   `layout_grid`, `layout_table` and `layout_multicol` never ask whether the box is replaced (read; `git grep
   'is_replaced\|replaced_size(\|get_intrinsic_size'` finds them asking about items only). An `<img>` with
   `display: flex` is fitted to its picture and laid out as an empty flex container. The intrinsic plan does not name this
   difference. For a `<button>` the receiver is `#11-button-layout`. For the others there is none (O2).

## §5. The value handed down

### §5.1 The type

A new file `dispatch.rs` in crates/layout/elidex-layout-block/src, re-exported from lib.rs:

```rust
/// How a formatting context reaches the others: the layout of a box, and the content sizes of a box.
/// The orchestrator builds the one production value.
#[derive(Clone, Copy)]
pub struct FormattingDispatch {
    /// Lays out one box by its formatting context.
    pub layout: fn(&mut EcsDom, Entity, &LayoutInput<'_>) -> LayoutOutcome,
    /// Content sizes of a box that is not replaced, on its own inline axis: box, its style, its
    /// participating children, its percentage reference (asked axis already `None`). Called only by
    /// `intrinsic::content_sizes_of`; everyone else asks `content_sizes` or `intrinsic_contribution`.
    pub content_sizes: fn(&mut EcsDom, Entity, &ComputedStyle, &[Entity], Size<Option<f32>>, &LayoutEnv<'_>)
        -> IntrinsicSizes,
}
```

`FormattingDispatch` (NEW) has one associated constant, `BLOCK_ONLY` (NEW): `layout_block_only` with
`compute_block_intrinsic`. `layout_block_only` stays; block/mod.rs calls it twice outside tests. It moves into the new file.

- **`LayoutEnv`**: the field `layout_child` becomes `dispatch: FormattingDispatch`; `LayoutEnv::from_input` takes the value.
- **Every function that takes `ChildLayoutFn`** takes `dispatch: FormattingDispatch` in the same position:
  `layout_block_inner`, `stack_block_children`, `layout_float`, `layout_flex`, `layout_grid`, `measure_item_content`,
  `layout_table`, `layout_multicol`. A direct call becomes `(dispatch.layout)(…)`, a call through the
  environment `(env.dispatch.layout)(…)`.
- **The measure**: `compute_intrinsic_sizes`, `content_sizes`, `intrinsic_contribution`, `intrinsic_on_parent_axis`
  and everything under them lose the `grid` parameter. `content_sizes_of` keeps the dropped asked axis, the
  replaced branch and `participating_children`, then calls `(env.dispatch.content_sizes)(…)` where its
  `match` stands today. The depth checks stay in the four entries.
- **The production value** is `DISPATCH` (NEW), a constant beside the classification: `dispatch_layout_child` with the orchestrator's
  content measure. It replaces `dispatch_layout_child` wherever that is passed as an argument.

### §5.2 The measure's `match`

In crates/layout/elidex-layout/src/intrinsic/mod.rs, `content_sizes_by_context` (NEW) matches on `formatting_context(style)`: flex to
`compute_flex_intrinsic`, grid to `elidex_layout_grid::compute_grid_intrinsic`, table to `compute_table_intrinsic`,
block, multicol and contents to `compute_block_intrinsic`. The three functions of elidex-layout-block become `pub`. Only the
block arm passes the reference on, as today; PR 5, PR 4 and PR 2 add it to their arms without touching the value.

The wrapper `compute_intrinsic_sizes` in that file existed to supply the grid pointer. It becomes a re-export, so
its test callers do not change.

**Why one measure pointer and not two.** The intrinsic plan (§5.2 item 2) puts the two questions, content sizes and
contribution, in the value, and the box rule around the orchestrator's `match`. Since PR 1 both questions, and the two
border-box forms, meet in one private function, `content_sizes_of`. A pointer there is enough for all four entries. Two
pointers would move the depth check, the replaced branch and the test counters (`MEASURES`) to the orchestrator, or
call back into elidex-layout-block. Everything a caller needs is still reached from `env` (O1).

Also rejected: a `&'static` table of functions (keeps `LayoutEnv`'s size but adds a load to every call); a trait
object (the same, with a trait that has one implementer; the plugin trait is `#11-layout-model-trait-has-no-measure`).

### §5.3 Tests

- **The formatter crates.** Many tests pass a layout function to a formatter. Each crate's tests/mod.rs defines
  one function with the formatter's name that takes the layout function, builds the value and calls the real
  formatter. It shadows the glob import, so the test files that call it stay as they are. This keeps multicol's
  tests/mid_break_flow.rs (1272 lines) untouched. Files that change: the four tests/mod.rs, the three tests/fragmentation.rs
  whose helper names the old type, grid's tests/references.rs, multicol's tests/prereqs.rs and tests/fill.rs.
- **Which measure those tests get.** Only two places outside the orchestrator reach the measure: grid's
  `area_input`, and elidex-layout-block's own intrinsic tests (read). There a box gets the flex, table or grid
  measure by `display` today, so `BLOCK_ONLY` would change it. Grid's test root and `intrinsic_pr1/mod.rs` each
  supply a content function with the arms they reach today; in the block crate the grid arm gives zero, as `no_grid` does.
  Flex, table and multicol tests never reach the measure and use `BLOCK_ONLY`'s.
- **elidex-layout-block.** The `LayoutEnv` literals and bare `layout_block_only` arguments name `BLOCK_ONLY`.

### §5.4 What is deleted

`ChildLayoutFn`; `GridIntrinsicFn` and its parameter; the field `layout_child`; the `match` in `content_sizes_of`;
the `match` on `display` in `dispatch_inner` and in the walk's `dispatch_children`; the body of the orchestrator's wrapper; `no_grid`.

| Command (`git grep -n … -- crates`) | At the base (run) | After |
|---|---|---|
| `GridIntrinsicFn` | 12 lines | 0 |
| `ChildLayoutFn` | 26 lines (one in a Cargo.toml description) | 0 |
| `'match style\.display'` under crates/layout | 3: intrinsic/mod.rs:165 (block crate), fixup_walk.rs:127, layout/mod.rs:212 | 1, the classification |

## §6. How "no change of behaviour" is shown

1. **A pin written first.** Commit 1 adds a test file `formatting_contexts.rs` (NEW) to the layout tests of elidex-layout, on unchanged code. One
   box B (`grid-template-columns: 11px 13px`, `column-gap: 7px`) holds two blocks, 30×10 and 50×20. For each of the 20
   `Display` values, with and without `column-count: 2`, and with and without an `ImageData`, it records what
   `dispatch_layout_child` at width 200 leaves (B's size and whether B has a box, the second child's offset from the first, whether
   the first child got an anonymous parent, whether B has `MulticolInfo`) and what the measure returns. The
   measure tells the contexts apart: block 50, flex 87, grid 31, table 0 (its children are not cells), replaced 60
   for a 60×30 picture (derived; min equals max). The values are taken from main's run, checked against these, and written
   as literals. Later commits change one line of this file, the one that builds the environment.
2. **The classification test** checks `formatting_context` against §4.2, value by value, 40 cases.
3. **The walk.** The existing `walk_equals_calls` in fixup_walk_sets.rs asserts that the walk and layout reach the same
   parents; `orphan_row_in_each_kind_of_container` covers the kinds.
4. **No existing assertion changes.** In test files the diff touches only the places of §5.3.
5. **The count tests of PR 1** pass unedited: `case17_one_fit_per_level`, `case31b_alternating_chain_counts`,
   and the block crate's counts.rs.
6. The three greps of §5.4 go into the PR text.

## §7. Speed

**Static cost (read / derived).**

- Layout: a call through a function pointer stays one. A parameter grows from one pointer to two, which fit in two
  registers. `LayoutEnv` grows by 8 bytes, copied by `deeper()`.
- The measure, per box that is not replaced: one indirect call where the `match` called directly (for a grid the pointer was
  there already), plus one `is_multicol` test (two field reads) for the block family. Each function of the measure passes one
  argument fewer. The same measure already clones the box's `ComputedStyle` at least twice and each child's at least once
  (`try_get_style` clones; read), so the addition should not be visible (derived).
- The unknown: release builds use `lto = true` and one codegen unit, so the compiler may turn today's pointers into direct calls,
  since only one value is ever passed. It may treat a pair differently. Only the measurement tells.

**Measurement (PM 2683).** `block_100` and `flex_20` of layout_bench.rs do not reach the measure (read: no
inline-level box, no grid), so an uncommitted driver runs a fixed number of `layout_tree` calls per case:

| Case | Reaches |
|---|---|
| `block_100`, `flex_20` | layout only |
| 100 auto-width inline-blocks with a word each | the fit, the block arm |
| inline-blocks nested 12 deep | 78 inline measures per layout (the intrinsic plan §9, derived) |
| an inline-flex of 20 items, nested 3 deep | the flex arm |
| a grid of 20 auto items with `justify-items: start`; an inline-grid, nested 3 deep | the grid arm, both ways in |
| an inline-table of 10 × 10 cells | the table arm |

Release builds of the PR's merge base and its head, run alternately, 15 pairs, median ratio; the same with base against base
as the A/A control. Limit 1.05. If a case is at the border or its A/A spread is wider than the limit: retired
instructions from `/usr/bin/time -l`, three runs each, median ratio, limit 1.02. If a case fails: first try passing `style` on so that the
content measures stop cloning it again, a saving in the same function; then report to the PM.

## §8. Commits, files and size

Each commit builds and passes its tests alone.

| # | Commit | Files | Lines (estimate) |
|---|---|---|---|
| 1 | The pin test, on unchanged code | the new test file, tests/mod.rs | +230 |
| 2 | The classification; `dispatch_inner` and the walk match on it | formatting.rs with its test, layout/mod.rs, fixup_walk.rs, and the row for `Display::Contents => LayoutBox {` in .claude/tools/layout-box-reader-allowlist.tsv, which records that line word for word | +160 / −30 |
| 3 | `FormattingDispatch` with the `layout` field only; `ChildLayoutFn` goes. Mechanical | dispatch.rs; the layout functions of all six crates; the test roots | +170 / −130 |
| 4 | The `content_sizes` field; the measure's `match` moves to the orchestrator; `GridIntrinsicFn` goes | intrinsic/{mod,block,table}.rs, grid helpers.rs and position.rs, the orchestrator's intrinsic/mod.rs and layout/mod.rs | +130 / −70 |
| 5 | The intrinsic plan's §5.2 corrected (O4) | docs only | ±25 |

About 107 production lines in 22 files name one of the two pointers (verified 2026-12-23 by a script over `git ls-files crates/layout`,
comments and tests excluded; the pattern was both type names, `layout_child`, `compute_grid_intrinsic`,
`layout_block_only`, `dispatch_layout_child` as a value, and `grid` as an argument under intrinsic/).

No file passes 1000 lines, so no split goes first. The largest production files touched, with lines at the base: grid
lib.rs 930, table lib.rs 920, block lib.rs 825 (it shrinks by about 25), grid helpers.rs 778, grid position.rs 771,
block/mod.rs 745, layout/mod.rs 681, multicol lib.rs 676. The largest test files touched are flex, grid and table tests/fragmentation.rs
(768, 835, 889) and elidex-layout-block's positioned/tests/absolute_fixed.rs (853). Block's intrinsic/mod.rs has 262
lines and fixup_walk.rs has 317.

## §9. Other work on the same lines

From `git diff --stat origin/main...<branch>`, 2026-12-23 (origin/main 78bb8351f; it adds nothing under crates/layout to the base).

| Work | Shared lines | What the later one takes in |
|---|---|---|
| Block-stack unit, `layout-block-stack-relative-cursor` at 962f452ca: 20 files under crates/layout (verified 2026-12-23) | `layout_float`'s parameters and its call; `stack_block_children`; the lib.rs of block, grid, multicol and table. It changes no line that names `layout_child`. In table lib.rs it deletes the line right after `LayoutEnv::from_input(input, layout_child)`, so a textual conflict is expected there; the rest should merge (derived) | If the entry PR is later: rename in the merged text, keep the unit's `FloatFrame` and offsets. The unit's new tests call the formatters and `layout_block_only` as today's do, so §5.3 leaves them unchanged |
| L1 BX-1, `bx1-document-root` at 33eacd67f: 10 files under crates/layout (verified 2026-12-23) | layout/mod.rs (`layout_root` becomes `layout_document` and passes `dispatch_layout_child`), fixup_walk.rs (the root's `match` goes) | The later one passes `DISPATCH` in `layout_document`, and drops the `Display` import of fixup_walk.rs, which has no use once both are in |
| L1 calc, `l1-calc-nested-comparisons` at a9b89a046: one layout file, block/tests/intrinsic_pr1/values_a.rs | none: it adds a test that calls `fx.measure`, whose signature stays | nothing |
| The layout-reuse umbrella, `layout-reuse-umbrella-plan` | docs only; it edits the intrinsic plan, not §5.2. Its writer-removal PR (no branch yet) will edit grid's `measure_item_content` around the two probe calls; its K0 edits every `LayoutInput` literal and waits for this PR | the writer-removal PR and this one, whichever is later, re-apply a one-word change |

The entry PR changes few characters in many places, so it should come after the block-stack unit (O5). It can land
on either side of BX-1.

## §10. What PR 5 needs, checked

PR 5 is not designed here. The question is whether `env` in the flex crate reaches what it will ask for.

| PR 5's question | Reached by | Enough? |
|---|---|---|
| An item's min-content and max-content on the container's inline axis, same orientation (row container: base size, automatic minimum) | `content_sizes(dom, item, ctx.item_basis().size, &env.deeper())`. `collect_flex_items`, `compute_automatic_minimum` and `layout_items_cross` all hold `env` (read), and `deeper()` is the depth the probe uses | yes |
| The item's own `width`, limits and edges for §4.5, §9.2 and §9.9.3 of CSS Flexbox 1 | `own_sizing`, already public, reads the style | yes |
| Column container: the cross (inline) size of an item that is not stretched | `content_sizes`, then `fit_inline_content` (public) with the container's inline size. The item then needs one probe, for its block size at that width | yes |
| The flex measure using flex layout's item list | PR 5 moves `compute_flex_intrinsic` to the flex crate and changes one arm of `content_sizes_by_context`. The container's reference already arrives there. It will need `child_reference` and `run_content_sizes`, private to the block crate today; PR 5 opens them when it has the caller | yes |
| An item in the **orthogonal** flow, on the container's inline axis | Nothing returns its content size on that axis: `content_sizes` answers on the item's own inline axis, and `intrinsic_contribution` gives the outer size, by a probe. This is the block-extent question, PR 4's (the intrinsic plan §5.1) | **no**; PR 5 keeps one probe for such an item |
| The main size of an item in a column container | the same block-extent question | **no**; it is the one probe per item named above |

Two things for PR 5's plan, neither of them a gap in the value:

- A table with a slot among its parts is left out by the fixup walk and is fixed up inside layout only
  (fixup_walk.rs; read). A probe runs that fixup; a measure does not. An item that holds such a table can measure
  differently before and after its first layout.
- A replaced item (§4.2, difference 3) is measured by its natural size whatever its `display`; the probe laid it out by `display`.

PR 3 needs `env` in `layout_float`, which has the value after this PR, and in positioned layout, which has `env` today.

## §11. Where the intrinsic plan no longer matches the code

For commit 5, all in its §5.2 unless said:

1. The measure's `match` is in `content_sizes_of`, not `compute_intrinsic_sizes` (PR 1), and stands after the replaced branch.
2. There are three `match`es, not two: BF-2 added the walk's.
3. There are three differences, not two: a replaced box with a flex, grid, table or multicol display is the third.
4. `ensure_table_wrappers` is gone; the question is `wraps_misparented_parts`.
5. `compute_grid_intrinsic` is passed by name in four places, not two: also by the orchestrator's wrapper and by itself.
6. One measure pointer, called under the box rule, instead of two entries that apply the rule around the `match` (if O1 is taken).
7. The names left open there: `FormattingContext`, `formatting_context`, `FormattingDispatch`.

#1166 did not touch this seam: it changed how lengths and percentages are carried (`Dimension` with a mixed form, passed by
reference; `Stated::Cyclic` holds the fixed part), not `ChildLayoutFn`, `LayoutEnv` or the measure's parameters.

## §12. Open, for the PM

| # | Decision | Recommendation | Why |
|---|---|---|---|
| O1 | One measure pointer (content sizes of a box that is not replaced) or the two the intrinsic plan names | One | The box rule, depth check and replaced branch stay in one place; callers ask the same functions as today (§5.2). D1 asks for one value with both entries, and this is one |
| O2 | The receiver for a replaced box, other than a button, whose `display` is flex, grid, table or multicol (§4.2, difference 3) | A new slot, proposed `#11-replaced-box-laid-out-by-inner-display`, owner Layout, Re-eval-date 2027-02-28. Not fixed here | CSS Display 3 §2.2 defines the inner display type for non-replaced elements only, so nothing asks for a flex or grid layout inside such a box: layout is the side to change. Fixing it changes values |
| O3 | Whether the walk's `match` joins the classification | Yes | A third copy would let the walk and layout drift apart. The walk already asks layout's own functions for everything else |
| O4 | Who corrects the intrinsic plan's §5.2 | This PR, commit 5 | The layout-reuse branch edits other sections of that file, so the two merge |
| O5 | The order with the block-stack unit | The unit first, then this PR | It is about to become a PR and has the larger logic change; this one is redone by a rename |
