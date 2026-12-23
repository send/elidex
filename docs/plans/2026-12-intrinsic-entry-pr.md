# The entry PR: one classification, and one value that carries layout and the measure

Layout · PM 2744 (go-ahead), 2107, 2152, 2772, 2773 · per-PR plan, draft 3, 2026-12-23 · under the umbrella
docs/plans/2026-12-intrinsic-contribution-producer.md ("the intrinsic plan"), §5.2, §6.1, §10.1 D1, D16, D17, D21 ·
base origin/main 9c3df786d, which has PR 1 (#1159), BF-2 (#1156) and #1166

"Read" marks a fact taken from the source at the base. "Derived" marks one worked out and not run. Nothing is
"measured" here: no cargo command was run. "The measure" is the code that returns min-content and max-content sizes.

## §1. What changes

Today layout picks a box's formatter in one `match` on `display`, the measure picks its own in a second, and the
table-fixup walk repeats layout's in a third. Two function pointers travel separately: `ChildLayoutFn` (layout) and
`GridIntrinsicFn` (the grid measure, because elidex-layout-block cannot call the grid crate). A formatter such as
flex holds the first and not the second, so it can lay an item out but cannot measure it.

After this PR there is one classification with three readers, and one `Copy` value that carries both pointers. No
result changes. PR 5 (flex) can then measure its items.

**ECS check.** The formatting context is a pure function of the `ComputedStyle` component, computed when it is asked
for. Nothing is stored, so there is no second copy to keep in step and no component to add. The value handed down is a
capability (which code runs), not state of an entity.

## §2. Coupled invariants

- **K — One classification.** `display` (with the column properties) is turned into a formatting context in one
  function. Every reader matches on its result, with no wildcard arm; no test copies the choice.
- **V — One value.** Layout and the measure travel together. No function takes one without the other.
- **N — No change of value.** Every box gets the formatter and the measure it gets today, also where the two differ.
- **S — Seats.** The choice is the orchestrator's (elidex-layout). The box rule, the replaced branch and the depth
  limit stay in elidex-layout-block, in one place each, and the types leave no way round them (§5.1).
- **T — Cost.** The measure takes at most one more indirect call per measured box.

| Pair | Required intersection |
|---|---|
| K × V | The value's measure is the function that matches on the classification, so a box cannot be laid out by one choice and measured by another. |
| K × N | Where layout and the measure differ today, the measure's arm calls what it calls today and says so (§4.2). The classification is shared; the answers are not forced equal. |
| K × S | The classification reads only the style, but it lives in elidex-layout because only that crate can act on every kind. The formatter crates do not see the enum. |
| K × T | The function is one `match` and, for the block family, one `is_multicol` test. Layout runs that test today; the measure does not (§7). |
| V × N | A test that passes its own layout function must also name a measure, and it must be the one the test reaches today (§5.3). |
| V × S | The value's type is defined in elidex-layout-block, which every formatter crate depends on. The production value is built once, in elidex-layout. |
| V × T | `LayoutEnv` grows by one pointer. The functions of the measure lose the `grid` parameter, and the content measures take the style already read. |
| N × S | A replaced box is answered before the pointer is called, as today. The content measures take an argument that only the code after that branch can build. |
| N × T | None: cost is judged on equal results. |
| S × T | The box rule stays a direct call. Only the choice of the content measure is indirect. |

## §3. Spec coverage map

The PR implements no specification step. The rows name the rules whose dispatch sites move. Numbers and titles are
from `.claude/tools/webref coverage-map`, quoted prose from `.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS DISPLAY 3 §2.2 Inner Display Layout Models: the flow, flow-root, table, flex, grid, and ruby keywords | definition: the inner display type "defines the type of formatting context that lays out its contents (assuming it is a non-replaced element)" | every value but `none` and `contents`; a replaced box differs (§4.2, difference 3) | the classification; `dispatch_inner`; the content measure | ✓ `Display` | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | definition: neither value generates a box | `contents` (§4.2, difference 2); `none` is filtered before dispatch | the same | ✓ `Display` | yes |
| CSS MULTICOL 1 §2 The Multi-Column Model | definition: `column-width` or `column-count` not `auto` makes a multicol container; §3.1 and §3.2 apply them to block containers only | the five values `is_multicol` accepts (§4.2, difference 1) | the same | ✓ `Display` | yes |
| CSS SIZING 3 §5.1 Intrinsic Sizes | definition: content sizes | flex, grid, table, block | `content_sizes_of` hands the choice over | ✗ `FormattingContext`: the multicol value is a named slot | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | all stages; output unchanged | the parents the walk reaches, by formatting context | `dispatch_children` in layout/fixup_walk.rs | ✓ `Display` | yes |

**Breadth**: K=4 specs, M=5 entries (verified 2026-12-23 by preflight.py). **Split decision**: the tool recommends a
split at K≥4. One PR is right here: the umbrella is already split, and the rows are one dispatch seen from four
specifications. Leaving the walk or the value out would leave two ways to choose a formatting context on main.

### §3.1 User-input touch audit

Page CSS controls `display` and the column properties, as today. No new input is read, no limit changes
(`MAX_LAYOUT_DEPTH` stays checked in the same functions), and the match covers every value, so a page cannot reach
an unhandled case.

## §4. The classification

### §4.1 The function

A new file `formatting.rs` in crates/layout/elidex-layout/src:

```rust
/// What lays out a box's contents: its formatting context (CSS Display 3 §2.2; Multicol 1 §2 for a
/// block container with columns), or `Contents` for a box that is not generated (Display 3 §2.5).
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
| `TableCaption` | Block / Multicol | block / multicol | block / **block** (1), if asked; the table measure skips captions | `transformed_caption_only_table_owns_absolute_once` / — | — |
| `TableRow` | Block | block, if ever dispatched: `layout_table` dispatches cells and captions only | block, if asked | — | — |
| `TableCell` | Block / Multicol | block / multicol | block / **block** (1) | `table_dispatches_to_table_layout` / — | `colspan_2_intrinsic_distributes` / — |
| `TableRowGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableHeaderGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableFooterGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableColumn` | Block | as `TableRow` | as `TableRow` | — | — |
| `TableColumnGroup` | Block | as `TableRow` | as `TableRow` | — | — |
| `Contents` | Contents | no box, zero size | **block** (2) | `a_boxless_dispatch_after_publish_leaves_the_phase_alone` | — |
| any other than `None` and `Contents`, **replaced** box | by `display` | the row's formatter; in the block arm the replaced branch of `layout_block_inner` | **the natural size** (3) | `control_that_is_flex` (the walk) | block crate: `case08_form_controls`, `case15_inline_image` |

The rows where layout and the measure differ. Each keeps today's result:

1. **Multicol.** Layout places columns; the measure adds none. Receiver: `#11-multicol-intrinsic-size-as-block`
   (owner Layout, PM 2773, 2027-02-28), named in a comment at the measure's arm.
2. **`contents`.** Layout makes no box; the measure would count the children as a block (for a `<button>`, give its
   natural size, by the replaced branch). Nothing asks it today: child lists come from `composed_children_flat`, which puts the children in the element's
   place, and `shrink_to_fit_input` asks for inline-level displays only (read). No slot; the arm's comment says this.
   On an image, an iframe, a canvas and the drawn controls `contents` computes to `none` (CSS Display 3 §2.5 and the list in
   its Appendix B, non-normative; `StyleSubject::UnusualHtml`), so there the pair does not arise at all. A `<button>` is not in
   that list: Appendix B removes its box and renders its contents as normal, which is what flattening the child list does.
3. **A replaced box whose `display` is flex, grid, table or, with columns, a block value.** `content_sizes_of` answers from
   `replaced_size` before it looks at `display`; `dispatch_inner` looks at `display` only, and the flex, grid, table and
   multicol formatters never ask whether their own box is replaced (read). Which side is wrong depends on the box:

| Box | Rule | Side to change, receiver |
|---|---|---|
| image, iframe, canvas: flex, grid | CSS Display 3 §2.2 gives an inner display type to non-replaced elements only | layout: `#11-replaced-element-with-table-display`, extended by PM 2772; this part starts when this PR lands, Re-eval-date 2027-01-31 |
| the same: columns | CSS Multicol 1 §3.1, §3.2 apply to block containers; a replaced element is not one (CSS Display 3 §A, "block box" note) | the same |
| the same: table, inline-table | CSS Tables 3 §2.1, note: such an element behaves by its outer display type | layout: the same slot, this part with BX-4 |
| the same: table-internal values, caption | CSS Display 3 §2.4: the used value is `inline` | none here: layout's block arm and the measure both use the natural size. How such a box is placed is not this PR's |
| `<button>`: flex, grid | HTML §15.5.3: it behaves as the computed value | **the measure**, which should ask the flex or grid measure: `#11-button-layout` |
| `<button>`: table, inline-table | HTML §15.5.3: it behaves as `flow-root` or `inline-block` | layout: `#11-button-layout` |
| other controls the engine draws | HTML §15.5.6 and its siblings describe the native appearance as an `inline-block` box. What a flex or grid `display` does to it is not established | recorded in `#11-replaced-element-with-table-display`, not decided here |

The code comment at the replaced branch of `content_sizes_of` names the two slots.

## §5. The value handed down

### §5.1 The types

In a new file `dispatch.rs` in crates/layout/elidex-layout-block/src, re-exported from lib.rs:

```rust
/// How a formatting context reaches the others: the layout of a box and its content sizes, as one value.
#[derive(Clone, Copy)]
pub struct FormattingDispatch { layout: LayoutFn, content_sizes: ContentSizesFn } // both private

pub type LayoutFn = fn(&mut EcsDom, Entity, &LayoutInput<'_>) -> LayoutOutcome;
pub type ContentSizesFn = fn(&mut EcsDom, &ContentQuestion<'_>, &LayoutEnv<'_>) -> IntrinsicSizes;

impl FormattingDispatch {
    pub const fn new(layout: LayoutFn, content_sizes: ContentSizesFn) -> Self;
    pub fn layout(self, dom: &mut EcsDom, entity: Entity, input: &LayoutInput<'_>) -> LayoutOutcome;
    pub(crate) fn content_sizes(self, dom: &mut EcsDom, box_: &ContentQuestion<'_>, env: &LayoutEnv<'_>) -> IntrinsicSizes;
}
/// Every box laid out and measured as a block container.
pub const BLOCK_ONLY: FormattingDispatch = FormattingDispatch::new(layout_block_only, compute_block_intrinsic);
```

In intrinsic/mod.rs, the argument of every content measure:

```rust
/// A box whose content sizes are asked on its own inline axis, after the depth check, the box rule and the
/// replaced branch. Only `content_sizes_of` builds one.
pub struct ContentQuestion<'a> {
    entity: Entity,
    style: &'a ComputedStyle,
    children: &'a [Entity],            // the participating children
    reference: Size<Option<f32>>,      // the box's percentage reference, the asked axis already `None`
}
```

All of `FormattingDispatch`, `LayoutFn`, `ContentSizesFn`, `BLOCK_ONLY` and `ContentQuestion` are (NEW). The question's
fields are private with `pub` readers.

**No way round the box rule.** The orchestrator's `match` lives in another crate, so `compute_flex_intrinsic`,
`compute_table_intrinsic` and `compute_block_intrinsic` must become `pub`, and `compute_grid_intrinsic` already is. All four take
`&ContentQuestion`, which nothing outside the module `intrinsic` can build. So they can be named anywhere, but called
only from inside a question that `content_sizes_of` asked. The pointer itself is private and its caller is
`pub(crate)`. No field has to be public. The one signature also lets `BLOCK_ONLY` name `compute_block_intrinsic` directly,
and the four functions read the style from the question instead of fetching (cloning) it again.

**What takes the value.**

- `LayoutEnv`: the field `layout_child` becomes `dispatch: FormattingDispatch`; `LayoutEnv::from_input` takes the value.
- `layout_block_inner`, `stack_block_children`, `layout_float`, `layout_flex`, `layout_grid`, `measure_item_content`,
  `layout_table`, `layout_multicol`: `dispatch: FormattingDispatch` where `ChildLayoutFn` was. Calls become
  `dispatch.layout(…)` and `env.dispatch.layout(…)`.
- `compute_intrinsic_sizes`, `content_sizes`, `intrinsic_contribution`, `intrinsic_on_parent_axis` and everything
  under them lose the `grid` parameter. `content_sizes_of` keeps the dropped asked axis, the replaced branch and
  `participating_children`, then builds the question and calls `env.dispatch.content_sizes(…)` where its `match` stands
  today. The depth checks stay in the four entries.
- `layout_block_only` stays and moves into dispatch.rs; tests call it directly. The two block-only wrappers in block/mod.rs
  pass `BLOCK_ONLY`.

The production value is `DISPATCH` (NEW), `pub(crate)`, beside the classification: `dispatch_layout_child` with the orchestrator's
content measure. It replaces `dispatch_layout_child` wherever that is passed as an argument. `dispatch_layout_child` itself stays
public. The re-export of `ChildLayoutFn` in the orchestrator's lib.rs goes with nothing in its place: no crate outside
crates/layout names it (`git grep -l ChildLayoutFn -- crates ':!crates/layout'` prints nothing).

### §5.2 The measure's `match`

In crates/layout/elidex-layout/src/intrinsic/mod.rs, `content_sizes_by_context` (NEW) matches on `formatting_context(question.style())`: flex to
`compute_flex_intrinsic`, grid to `compute_grid_intrinsic`, table to `compute_table_intrinsic`; block, multicol and
contents to `compute_block_intrinsic`. The reference reaches every arm in the question; today only the block measure
uses it, and that does not change. PR 5, PR 4 and PR 2 use it without touching the value.

The wrapper `compute_intrinsic_sizes` in that file goes. It existed to supply the grid pointer, and only tests call
it; they import the block crate's function of the same name, and their calls stay as written. The re-export of
`shrink_to_fit_width` there has only a test as user and goes too, so the module becomes private.

**Why one measure pointer and not two** (PM 2772). The intrinsic plan puts two questions in the value, content sizes and
contribution, with the box rule around the orchestrator's `match`. Since PR 1 both, and the two border-box forms, meet
in `content_sizes_of`, so one pointer there serves all four entries. Two would move the depth check, the replaced
branch and the test counters (`MEASURES`) to the orchestrator.

Rejected: a `&'static` table of functions (a load on every call); a trait object (the same, with one implementer; the plugin trait is
`#11-layout-model-trait-has-no-measure`).

### §5.3 Tests

Tests pass the value where they call. No helper keeps the old parameter, and no test function chooses a measure by `display`.

Call sites (counted 2026-12-23 by a script over the test files of `git ls-files crates/layout`: each layout function used
as a value, comments, imports and the functions' own definitions excluded):

| What tests pass today | Sites | Tomorrow |
|---|---|---|
| `layout_block_only`: block 43, flex 95, grid 77 | 215 | `BLOCK_ONLY` |
| `layout_child_fn` (multicol), a copy of `layout_block_only` | 70 | `BLOCK_ONLY`; the copy goes, and with it its name in the comments at mid_break_flow.rs 1039 and prereqs.rs 22 |
| `test_layout_child` (table), another copy | 103 | `BLOCK_ONLY`; the copy goes. The three calls by name inside closures (box_model.rs 869, 873, 930) become `layout_block_only` |
| A closure that observes and then calls block layout: block tests/height_replaced.rs 829, 873; flex references.rs 29, spec_compliance.rs 28; grid writing_mode.rs 407; table box_model.rs 866, 929 | 7 | `FormattingDispatch::new(closure, compute_block_intrinsic)` |
| A function of the test's own: block `test_layout` 4; grid `counting_layout` 1, `dispatch` 1, `visit` 3; multicol `layout_child_nested` 5 | 14 | the same |
| The grid pointer: `no_grid` 2, the `unreachable!` closure at block/tests/mod.rs 222 | 3 | the argument goes; the last takes `BLOCK_ONLY` in its environment |
| Orchestrator, `dispatch_layout_child`: intrinsic/mod.rs 32; flex_assignment.rs 744; grid_alignment/boundaries.rs 79, 461; intrinsic_pr1.rs 73 | 5 | `DISPATCH` |
| Orchestrator, its own function: `observe` (flex_assignment.rs 72), `record_area_probe` (boundaries.rs 56) | 2 | `FormattingDispatch::new(f, content_sizes_by_context)` |

The `crate::layout_flex(…)`, `crate::layout_grid(…)` and `crate::layout_table(…)` calls in the three writing_mode.rs files
are among the first and third rows. The six helpers `do_layout_*` and `do_layout_*_fragmented` take
`dispatch: FormattingDispatch` in place of `ChildLayoutFn`.

**Which cases need another measure than block's** (read, derived):

- elidex-layout-block, `intrinsic_pr1`: **one**, `intrinsic_flex_gap_keeps_the_fixed_term`, which measures a flex container. It moves to
  elidex-layout's tests/intrinsic_pr1.rs with its assertion unchanged and runs the production value. Its gap,
  `calc(10% + 10px)`, is built in the case by `resolve_non_negative_dimension`, as formatter_sizing.rs 31 does; the helper `mixed_size` stays
  in values_a.rs for its other user. The others measure block, inline-block, cell or
  replaced boxes; case 14 builds a flex and a grid parent but measures the item. They use `compute_block_intrinsic`.
- elidex-layout-grid: **none**. `area_input` measures an item only where `uses_inner_inline` holds. Every item in these
  tests that is itself a grid or a flex container is stretched, subgridded or has a stated inline size, so it is not
  measured. The items that are measured are blocks: the centred one (references.rs 235), the baseline ones, and the `horizontal-tb`
  items of the vertical grids, whose inline axis is the grid's block axis, indefinite while rows are sized (writing_mode.rs from
  line 49 on; references.rs 73).
- flex, table, multicol: **none**; those crates do not reach the measure.

A one-off run in commit 5's working tree confirms all three: `compute_block_intrinsic` itself panics, uncommitted, when the
question's box has a flex, grid or table `display`, and the tests of the five formatter crates run. That covers `BLOCK_ONLY` and every
`FormattingDispatch::new(…, compute_block_intrinsic)`. A test that panics moves to elidex-layout the same way.

`visit` and `layout_child_nested` choose between two **layouts** by style, to nest the formatter under test in itself. They exist today, choose no
measure and stay.

**mid_break_flow.rs.** It has 1272 lines and 26 calls to edit, so the 1000-line rule applies, and there is a seam: tests of the lines
of a broken inline context, and tests of an atomic box placed in its column. The second group (one test at 381, five from
996, the helpers `midbreak_ifc_with_atomic`, `inline_block_style`, `atomic_run_position`, `box_origin`) shares only the constant `LONG_TEXT`
with the first (checked by name). It moves to `mid_break_atomics.rs` (NEW) first: about 490 and 800 lines.

### §5.4 What is deleted

`ChildLayoutFn` and its re-export; `GridIntrinsicFn` and its parameter; the field `layout_child`; the `match` in
`content_sizes_of`; the `match` on `display` in `dispatch_inner` and in the walk; the orchestrator's wrapper; in tests `no_grid`,
`layout_child_fn`, `test_layout_child`.

| Command (`git grep -n … -- crates`) | At the base (run) | After |
|---|---|---|
| `GridIntrinsicFn` | 12 lines | 0 |
| `ChildLayoutFn` | 26 lines (one in a Cargo.toml description) | 0 |
| `'match style\.display'` under crates/layout, tests included | 3: intrinsic/mod.rs:165 (block crate), fixup_walk.rs:127, layout/mod.rs:212 | 1, the classification |

docs/design/ja/layout-full-spec-plan.md names `ChildLayoutFn` on 8 lines. It is the record of a finished
program (written in March 2026; one of the lines quotes a signature that has since changed), so it stays.

## §6. How "no change of behaviour" is shown

1. **A pin written first.** Commit 2 adds `formatting_contexts.rs` (NEW) to the layout tests of elidex-layout, on unchanged code. One
   box B (`grid-template-columns: 11px 13px`, `column-gap: 7px`) holds two blocks, 30×10 and 50×20. For each of the 20
   `Display` values, with and without `column-count: 2`, and with and without an `ImageData`, it records what
   `dispatch_layout_child` at width 200 leaves (B's size and whether B has a box, the second child's offset from the first, whether
   the first child got an anonymous parent, whether B has `MulticolInfo`). The measure is asked on a **second, fresh DOM**, since layout runs table
   fixup and so changes the answer for a table. Expected there: block 50, flex 87, grid 31, table 0 (the children are
   not cells yet), replaced 60 for a 60×30 picture (derived; min equals max). The values are taken from main's run,
   checked against these, and written as literals. Later commits change two lines of the file: commit 4 the one that builds the
   environment, commit 5 the import of `compute_intrinsic_sizes`.
2. **The reference reaches the block measure.** Same commit, in tests/intrinsic_pr1.rs: in a block of height 200, an auto-width
   `inline-block` with `height: 50%` holds a 60×30 picture with `height: 100%`. The picture is 100 high and 200 wide, and the
   inline-block is fitted to 200. Without the reference the measure gives 60 (derived).
3. **The walk.** Same commit, in fixup_walk_sets.rs: `walk_equals_calls` for each kind of container, over content on which the
   arms of `dispatch_children` differ. Each case also asserts whether the inner box was visited, so that walk and layout
   cannot be wrong together. A plain block child does not do: every arm but the table's visits it (derived from the walk's arms).

   | Case: an orphan cell in … | Block | Multicol | Flex | Grid |
   |---|---|---|---|---|
   | R: a block child of a **replaced** container | no | yes | yes (`control_that_is_flex`) | yes |
   | I: a block inside an **inline** child | no | no | yes | yes |
   | F: a **fixed** box in a relative block child (grid items get no viewport) | yes | yes | yes | no |

   | Pair of arms | Separated by |
   |---|---|
   | block, multicol | R |
   | block, flex | R, I |
   | block, grid | R, I, F |
   | multicol, flex | I |
   | multicol, grid | I, F |
   | flex, grid | F |
   | table, any other | any table: only its arm runs fixup on the table itself. One case with a plain table and one with a replaced one |
   | contents, any other | no case. The arm adds nothing, and no page reaches it: child lists leave `contents` boxes out, and on the document element it computes to `block`. The pin covers layout's arm, the classification test the value |

   The inline forms take the same arms; the classification test covers them.
4. **The classification test** checks `formatting_context` against §4.2, value by value, 40 cases.
5. **No existing assertion changes.** In test files the diff is the substitutions of §5.3, the import of
   `compute_intrinsic_sizes` in the three test modules of elidex-layout that use it (intrinsic/mod.rs, tests/intrinsic_pr1.rs 9, the pin), and two
   moves (one case, one file split).
6. **The count tests of PR 1** pass with their numbers: `case17_one_fit_per_level`, `case31b_alternating_chain_counts`,
   and the block crate's counts.rs.
7. The three greps of §5.4 go into the PR text.

## §7. Speed

**Static cost (read / derived).**

- Layout: a call through a function pointer stays one. A parameter grows from one pointer to two, which fit in two
  registers. `LayoutEnv` grows by 8 bytes, copied by `deeper()`.
- The measure, per box that is not replaced: one indirect call where the `match` called directly (for a grid the pointer was
  there already), plus one `is_multicol` test (two field reads) for the block family. Each function passes one argument
  fewer, and a content measure no longer clones the box's `ComputedStyle` a second time (`get_style` clones; read), which
  should outweigh the call (derived).
- The unknown: release builds use `lto = true` and one codegen unit, so the compiler may turn today's pointers into direct calls,
  since only one value is ever passed. It may treat a pair differently. Only the measurement tells.

**Measurement (PM 2683).** `block_100` and `flex_20` of layout_bench.rs do not reach the measure (read: no
inline-level box, no grid), so a driver runs a fixed number of `layout_tree` calls per case. It is not committed; its source is kept beside the
results in the PM's handoff/layout directory:

| Case | Reaches |
|---|---|
| `block_100`, `flex_20` | layout only |
| 100 auto-width inline-blocks with a word each | the fit, the block arm |
| inline-blocks nested 12 deep | 78 inline measures per layout (the intrinsic plan §9, derived) |
| an inline-flex of 20 items, nested 3 deep | the flex arm |
| a grid of 20 auto items with `justify-items: start`; an inline-grid, nested 3 deep | the grid arm, both ways in |
| an inline-table of 10 × 10 cells | the table arm |

Release builds of the PR's merge base and its head, run alternately, 15 pairs, median ratio; the same with base against base
as the A/A control. Limit 1.05. A median from 1.03 to 1.05, or an A/A spread wider than the limit, is settled by retired
instructions (`/usr/bin/time -l`, three runs each, median ratio, limit 1.02). If a case fails, the cause is found first
(a profile, then the two pointers changed one at a time) and that is what gets fixed; no unrelated saving is set against it. If it cannot be
fixed inside this shape, the PM decides.

## §8. Commits, files and size

Each commit builds and passes its tests alone. A day before the PR is opened the lane tells the PM, and it lands before II-2
(the intrinsic plan, D16 and D21).

| # | Commit | Files | Lines (estimate) |
|---|---|---|---|
| 1 | The split of mid_break_flow.rs, a pure move | it, `mid_break_atomics.rs`, multicol tests/mod.rs | +495 / −475 |
| 2 | Tests on unchanged code: the pin, the reference case, the walk cases; the flex-gap case moves here | elidex-layout tests: the new file, mod.rs, intrinsic_pr1.rs, fixup_walk_sets.rs; block values_a.rs | +400 / −12 |
| 3 | The classification; `dispatch_inner` and the walk match on it | formatting.rs with its test, layout/mod.rs, fixup_walk.rs; the row for `Display::Contents => LayoutBox {` in .claude/tools/layout-box-reader-allowlist.tsv, which records that line word for word; the section number for `contents` (CSS Display 3 §2.5, not §2.8) in the comments at layout/mod.rs:213, elidex-layout-block helpers.rs:326 and elidex-style resolve/mod.rs:553, and for blockification (§2.7) at resolve/mod.rs:273 | +165 / −40 |
| 4 | `FormattingDispatch` with its layout half and `BLOCK_ONLY`; `ChildLayoutFn` goes. Mechanical | dispatch.rs; the layout functions of all six crates; every test file of §5.3 | +540 / −560, mostly one word a line |
| 5 | The measure half and `ContentQuestion`; the `match` moves to the orchestrator; `GridIntrinsicFn` and the wrapper go | dispatch.rs, intrinsic/{mod,block,table}.rs, grid helpers.rs and position.rs, the orchestrator's intrinsic/mod.rs, layout/mod.rs and lib.rs; the import in tests/intrinsic_pr1.rs and in the pin; the 26 test sites that name a measure or the grid pointer (§5.3, verified 2026-12-23) | +170 / −130 |
| 6 | The intrinsic plan corrected (§11) | docs only | ±35 |

About 107 production lines in 22 files name one of the two pointers (verified 2026-12-23 by a script over `git ls-files crates/layout`,
comments and tests excluded; the pattern was both type names, `layout_child`, `compute_grid_intrinsic`,
`layout_block_only`, `dispatch_layout_child` as a value, and `grid` as an argument under intrinsic/).

After commit 1 no touched file is over 1000 lines, and none comes near it: the edits to the large ones replace a word. Largest production
files, lines at the base: grid lib.rs 930, table lib.rs 920, block lib.rs 825 (it shrinks by about 25), grid helpers.rs 778,
grid position.rs 771, block/mod.rs 745, layout/mod.rs 681, multicol lib.rs 676. Largest test files: table box_model.rs 943 and structure.rs 932,
block relpos_subflow.rs 910, grid subgrid.rs 903, table fragmentation.rs 889, block height_replaced.rs 881 and absolute_fixed.rs 853.

## §9. Other work on the same lines

From `git diff --stat origin/main...<branch>`, 2026-12-23. Each branch merges into origin/main cleanly (`git merge-tree`).

| Work | Shared lines | What the later one takes in |
|---|---|---|
| Block-stack unit, `layout-block-stack-relative-cursor` at 2b5785122: 20 files under crates/layout (verified 2026-12-23). It lands first (PM 2772) | `layout_float`'s parameters and its call; `stack_block_children`; the lib.rs of block, grid, multicol and table. It changes no line that names `layout_child`. In table lib.rs it deletes the line right after `LayoutEnv::from_input(input, layout_child)`, so a textual conflict is expected there | This PR: rename in the merged text, keep the unit's `FloatFrame` and offsets, and pass `BLOCK_ONLY` in its new tests (position_independence.rs, abspos_area.rs, row_extent.rs, multicol fill.rs). Recount §5.3 |
| L1 BX-1, `bx1-document-root` at 4f15c4d6a: 10 files under crates/layout (verified 2026-12-23) | layout/mod.rs (`layout_root` becomes `layout_document` and passes `dispatch_layout_child`), fixup_walk.rs (the root's `match` goes), lib.rs, tests/intrinsic_pr1.rs | The later one passes `DISPATCH` in `layout_document`, and drops the `Display` import of fixup_walk.rs, unused once both are in |
| L1 calc, `l1-calc-nested-comparisons` at d95c23701: two test files | block intrinsic_pr1/values_a.rs: a new test next to the case that moves out, using `fx.measure`, whose signature stays. Table tests/sizing.rs: a new test that passes `test_layout_child` | The later one writes `BLOCK_ONLY` there |
| The layout-reuse umbrella, `layout-reuse-umbrella-plan` | docs only. Its writer-removal PR (no branch yet) will edit grid's `measure_item_content` around the two probe calls. Its K0, which would edit every `LayoutInput` literal, is built only if the PM opens it after measuring (PM 2768) | the writer-removal PR and this one, whichever is later: a one-word change |

## §10. What PR 5 needs, checked

PR 5 is not designed here. The question is whether `env` in the flex crate reaches what it will ask for.

| PR 5's question | Reached by | Enough? |
|---|---|---|
| An item's min-content and max-content on the container's inline axis, same orientation (row container: base size, automatic minimum) | `content_sizes(dom, item, ctx.item_basis().size, &env.deeper())`. `collect_flex_items`, `compute_automatic_minimum` and `layout_items_cross` all hold `env` (read), and `deeper()` is the depth the probe uses | yes |
| The item's own `width`, limits and edges for §4.5, §9.2 and §9.9.3 of CSS Flexbox 1 | `own_sizing`, already public, reads the style | yes |
| Column container with a definite inline size: the cross size of an item of the same orientation with an auto inline size that is not stretched (a stretched one takes the line's) | `content_sizes`, then `fit_inline_content` (public) with the container's inline size. The item then needs one probe, for its block size at that width | yes |
| The flex measure using flex layout's item list | PR 5 moves `compute_flex_intrinsic` to the flex crate and changes one arm of `content_sizes_by_context`. The container's reference already arrives there. It keeps taking `&ContentQuestion`. It will need `child_reference` and `run_content_sizes`, private to the block crate today; PR 5 opens them when it has the caller | yes |
| An item in the **orthogonal** flow, on the container's inline axis | Nothing returns its content size on that axis: `content_sizes` answers on the item's own inline axis, and `intrinsic_contribution` gives the outer size, by a probe. This is the block-extent question, PR 4's (the intrinsic plan §5.1) | **no**; PR 5 keeps one probe for such an item |
| The main size of an item in a column container, where the flex basis is content-based or the automatic minimum applies | the same block-extent question | **no**; it is the one probe per item named above |

Two things for PR 5's plan, neither of them a gap in the value:

- A table with a slot among its parts is left out by the fixup walk and is fixed up inside layout only
  (fixup_walk.rs; read). A probe runs that fixup; a measure does not. An item that holds such a table can measure
  differently before and after its first layout. BX-4 ends that (`#11-anonymous-table-fixup-source-preservation`).
- A replaced item (§4.2, difference 3) is measured by its natural size whatever its `display`; the probe laid it out by `display`.

PR 3 needs `env` in `layout_float`, which has the value after this PR, and in positioned layout, which has `env` today.

## §11. Corrections to the intrinsic plan (commit 6)

In its §5.2 unless said:

1. The measure's `match` is in `content_sizes_of`, not `compute_intrinsic_sizes` (PR 1), and stands after the replaced branch.
2. There were three `match`es, not two: BF-2 added the walk's.
3. There are three differences, not two; the third is §4.2's, with its receivers.
4. `ensure_table_wrappers` is gone; the question is `wraps_misparented_parts`.
5. `compute_grid_intrinsic` was passed by name in four places, not two: also by the orchestrator's wrapper and by itself.
6. One measure pointer, called under the box rule, instead of two entries that apply the rule around the `match` (PM 2772; also §10.1 D1).
7. The names left open there: `FormattingContext`, `formatting_context`, `FormattingDispatch`, `BLOCK_ONLY`, `DISPATCH`.
8. The owner of `#11-multicol-intrinsic-size-as-block` is Layout, not the PM (PM 2773): §10.1 D15, and the mention in §4.

#1166 did not touch this seam: it changed how lengths and percentages are carried, not `ChildLayoutFn`, `LayoutEnv` or the
measure's parameters.

## §12. Decided, and open

| # | Decision | Decided |
|---|---|---|
| O1 | One measure pointer or two | One (PM 2772; §5.2) |
| O2 | The receiver for a replaced box, other than a button, with a flex, grid or multicol display | `#11-replaced-element-with-table-display`, extended (PM 2772; §4.2) |
| O3 | Whether the walk's `match` joins the classification | Yes (PM 2772) |
| O4 | Who corrects the intrinsic plan | This PR, commit 6 (PM 2772) |
| O5 | The order with the block-stack unit | The unit first (PM 2772) |
| O6 | The owner of `#11-multicol-intrinsic-size-as-block` | Layout (PM 2773) |

Open: nothing.
