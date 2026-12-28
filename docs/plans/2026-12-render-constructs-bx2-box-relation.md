# BX-2: the box relation, its single entry, and fixup's invocation (per-PR plan-memo)

- **Draft 4**, 2026-12-20. The review of draft 3 (`9f075e4de`) returned 5 IMP and 1 MIN, all accepted (PM 1986); the one
  of draft 2 (`4529e5b26`) 12 IMP and 1 MIN (PM 1961). §11 says where each landed. Owner: Layout; L3 reviews the accessibility readers and gives the answer type. Base:
  `428263f9d` for §4 to §6, `375aeb19d` for §7 on; what draft 3 adds was read at `d1692a60f`.
- Parent: `2026-12-render-constructs-out-of-dom-tree.md`, row BX-2 of §5, with §4, §5.3 and §5.4. The question "does
  this get a box" is `2026-12-box-generation-predicate.md` ("the predicate memo"), which has passed review (PM 1941).
- Everything here is from reading the code. Nothing was run. §10 lists what needs another lane's answer before code.

## §0. Results

1. **Every fixup write can be invoked before layout** (§4). Fixup reads the tree, the computed `display` and the
   parent's inherited style, and no result of layout. The stop rule of the umbrella's BX-2 row does not fire. But the
   move would change output in two ways today, because widths are measured before fixup and a reused wrapper is
   handled wrongly. **Five small PRs come first, each with a red test (§4.3)**, so that BX-2 stays neutral.
2. **The set of parents fixup visits is not "every container"** (§4.2). Layout never dispatches a block inside an
   inline box, so fixup never runs there today. The hoisted walk has to leave the same parents out.
3. **The readers do not all agree today** (§6). K1 to K8 list the differences, each with the answer one entry gives.
   All that can be seen on a page are fixed before BX-2: K1b, K1c, K4, K6 (PM 1928) and, from the review of draft 2,
   K2 and K7 (§4.3). K3 needs nothing, and K8's reader is deleted.
4. **The slice is cut in three** (§9, PM 1951): the publishing entry and the fixup hoist, in either order, then the
   relation with its readers.
5. **BX-2 needs one of the umbrella's two style queries, not both** (§7.3). The second one keeps derived copies
   current, and BX-2 has no copy yet.
6. **The sweep of old boxes keeps its own key** (§7.7). The umbrella has BX-2 replace it by membership; that would leave
   boxes the sweep removes today. The umbrella's sentence changes with this memo (PM 1955).

## §1. What BX-2 adds, and what stays

Added: the box-tree crate with the relation, its provenance and its stamp; the predicate module; the box-construction
phase; one read entry for layout, paint and hit test; one entry that publishes layout; the public-target query.

Unchanged: what a page looks like, and the DOM after a pass. Wrappers and pair entities are still DOM nodes, and enter
the relation as `Principal` members. BX-3 and BX-4 take them out.

## §2. Coupled invariants

| | Invariant |
|---|---|
| V1 | **Window.** Fixup's writes end before the relation is built. From then to the end of layout nothing writes the tree |
| V2 | **Same parents.** Fixup visits exactly the parents that dispatch visits today (§4.2) |
| V3 | **One answer.** Every reader of class A (§5) gets children, parent and root from the relation |
| V4 | **Validity.** A view exists only while its root, the tree version and the style generation match (§7.3) |
| V5 | **One writer.** Only box construction writes the relation |
| V6 | **One question.** Who is a member is asked of the predicate only |
| V7 | **One publisher.** Layout results that others read come from one entry (§7.5) |

| Pair | Where they meet |
|---|---|
| V1 × V2 | The walk must ask layout's own collectors and limits, not a description of them (§4.2). It also changes the tree it walks: it reads a parent's children after that parent's fixup, so it enters the new wrappers |
| V1 × V3 | Fixup's own readers (class B) run before the relation exists and stay on the projection |
| V1 × V4 | The stamp is taken after the last tree write, so a pass never invalidates its own view |
| V1 × V5 | Two phases and two writers: fixup writes the DOM and no relation, construction the reverse |
| V1 × V6 | The predicate is asked after fixup; fixup itself reads `display`, as today, until BX-4 |
| V1 × V7 | The paged entry does not publish, but it runs both phases too |
| V2 × V3 | A parent that dispatch skips is still a member with children: paint reads them today |
| V2 × V4 | Visited parents depend on structure, `display`, `position`, `float`, replacedness **and `has_transform`, which the sample can change**. Every pass runs the walk again, after the sample, so none of these needs a place in the stamp |
| V2 × V5 | The fixup walk keeps its state in arguments and records nothing in the relation |
| V2 × V6 | "Dispatch reaches it" is not "it has a box": §4.2 is a separate test, in the fixup walk only |
| V2 × V7 | Both entries use the one walk, so print and screen wrap the same parents |
| V3 × V4 | Layout, paint and hit test each ask for the view; a reader that gets none has no fallback to the DOM |
| V3 × V5 | What a reader gets cannot be turned into a write (§7.2) |
| V3 × V6 | A reader does not ask the predicate again; membership is the answer |
| V3 × V7 | A hit and a rebuild of the display list first bring layout up to date, then read the view (§7.5) |
| V4 × V5 | A rebuild replaces all members; a former member loses its component in the same build |
| V4 × V6 | Whatever the predicate reads must advance one of the two versions when it changes |
| V4 × V7 | On exit the paged entry removes the stamp, because it has overwritten the styles |
| V5 × V6 | The rules' crates supply answers and get no writer |
| V5 × V7 | Construction is a phase inside the entry; nobody calls it alone |
| V6 × V7 | One pass asks every question on the same, sampled style |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | `none` | the element and its descendants have no box | construction, through the predicate | ✓ | yes |
| CSS DISPLAY 3 §2.5 Box Generation: the none and contents keywords | `contents` | no own box; children and pairs go to the nearest ancestor box | construction | ✓ | yes |
| CSS DISPLAY 3 §1 Introduction | box tree | elements and text sequences have boxes, in tree order | construction | ✓ for elements and Text; pairs in BX-3 | yes |
| CSS TABLES 3 §2.2.1 Fixup Algorithm | all stages | output unchanged, invocation moved | the fixup walk | no: today's gaps stay, BX-4 | yes |
| CSS FLEXBOX 1 §4 Flex Items | items | a container's in-flow children become items | the walk reaches each item | ✓ | yes |
| CSSOM VIEW 1 §5 Extensions to the Document Interface | hit testing | the result is the element associated with the box | the public-target query | **no**: the internal hit can still be a pair's Text or a fixup wrapper, as today, until BX-3 and BX-4 | yes |

**Breadth**: K=4, M=6. The size is in the readers (48 lines in 7 crates), not in the specifications; §9 cuts it.

### §3.1 User-input touch audit

Tree shape, `display` and depth come from the page. Construction and the fixup walk use an explicit stack, so a deep
tree does not overflow the program stack. Today's limits stay: the one on nested `contents` elements in construction
(§7.4), and those of layout, paint and hit test.
## §4. Fixup's invocation

### §4.1 What each write reads

| W-rows | Function | Reads | Reads a layout result? |
|---|---|---|---|
| W1–W5 | `ensure_table_wrappers` | the parent's flat children, their `display`, the pool of marked wrappers, the parent's style | no |
| W6, W7, W9, W10 | `wrap_non_matching_children`, `take_or_create_anonymous` | the children of a row group or a row, their `display`, the pool, the parent's style | no |
| W8, W10, W11 | `find_or_create_anonymous`, the direct-cell step of `layout_table` | the table's flat children, their `display`, the parent's style | no |

Three facts make "once, before layout" equal to "at each dispatch":

- **Layout does not change a `display` that fixup reads.** One production site in the layout crates wrote it,
  the blockify write of grid layout. The style pass had already blockified that child: `adjust_display` does it for
  every child whose effective parent is a flex or grid container. The write was a no-op, and the writer-removal PR
  deleted it (K8). R5 and the ratchet's kind `style` keep layout from writing styles.
- **`display` is not animatable** (`is_animatable("display")` is asserted false in `elidex-css-anim`), so the sample
  between style and layout does not change it either. `apply_animated_value` ignores the property, which its own test
  `apply_unknown_property_ignored` asserts, so a `display` in an `@keyframes` rule does not reach the style.
- **Within a pass, a second run does nothing.** After the first run no orphan is left, so each function returns at
  its "nothing to wrap" test. Probes and repeated dispatches therefore add no tree change today.
- **Correction (PM 2767, 2026-12-23): the first run is not always the walk's.** A table one of whose parts (the
  table, a row group or a row) is a slot is left out by the walk, with everything below it (`walk_leaves_out`,
  `in_left_out_table`, PM 2705). There the calls inside layout are the first and only fixup, and they write the tree
  during layout. Every sentence of this memo that says the old calls write nothing holds for the parents the walk
  visits, and not below a left-out table.

**These three are about what fixup writes. Two things around it are not neutral** (the review of draft 2): what layout
measures *before* it reaches a parent's fixup, and what table layout keeps in its list of rows *across* fixup. §4.3's
BF-1 and BF-2 settle both first.

Inside one table the order is kept: direct cells into a row (W11), then row groups (W6, W7), then rows. Across
containers, an outer container is fixed before an inner one, which is the order a pre-order walk gives.

### §4.2 Which parents are visited

The walk visits a parent if layout dispatch would reach it. **It asks the code that decides this, and holds no
description of its own.** Draft 2 had one ("the nearest positioned ancestor was dispatched"), and it was wrong: a
transformed static inline drops the fixed boxes below it, and a replaced inline stops the collection.

| From a parent the walk is at | Next | Asked of |
|---|---|---|
| the Document; a block container; a flex or grid container; a multicol container | its block-level in-flow children, floats and items | the flat child list and the display tests the algorithm uses |
| a container with inline content | the atomic inlines inside it, at any depth of inline elements | the rule of `collect_inline_items_inner`, taken out as a function both call |
| a box that lays out positioned descendants (positioned, transformed, or the owner of the initial containing block) | the two lists | `collect_positioned_descendants` itself, with the same entity; for a fixed box also the condition on `env.viewport` in `layout_positioned_children` |
| a table | captions, then the cells **of the grid** | the table crate returns them from the function that did the fixup: rows past `MAX_TABLE_ROWS` or the occupancy budget and cells past `MAX_TABLE_COLS` are not in it |
| an element laid out as replaced | nothing | `is_replaced`, made visible to `elidex-layout` for this |

**The initial containing block has no working owner on `main`.** `layout_root` never lays out positioned descendants, and
`layout_block_inner` treats only a parentless element as the root, which `html` is not. So in a parsed document an
absolutely positioned or fixed box with only static ancestors gets no box. L1 fixes this first: `layout_root` and the
paged entry become the owner (PM 1995). **BF-2 lands after that fix**, and its walk starts in the same two places. Orphan
table parts in such boxes are then reached and wrapped, by the fix and not by the walk (F2c).

Dispatch therefore does not reach a non-atomic block inside an inline element: `<span><div><p style="display:
table-cell">` is not wrapped today. The first three rows give that without a rule of their own.

**The replaced element itself is reached.** `dispatch_inner` calls fixup before the layout algorithm returns early, so
the direct children of `<button style="display: block">` are wrapped today, and their own children are not. An element
with `display: flex`, `grid` or `table` is laid out as a container also when it is a control, so there the walk goes on.

**Depth is layout's depth, not box depth.** A dispatch adds one. A row group and a row are not dispatched and add none,
so nested tables would reach a limit on box depth first. The limit also cuts differently: at `MAX_LAYOUT_DEPTH`
`dispatch_inner` still wraps the parent's direct children, while `layout_table` returns before its own fixup. The walk
keeps both, with a cell at the limit and one on each side (F1).

**How this is checked.** §4.3's BF-2 adds the walk while the old calls are still in place, so one binary holds both: a
test hook records the parents on which the old calls run, and the set must equal the walk's, on every fixture of the
layout crates and on the cells of §8. The old calls must also write nothing, except below a left-out table (§4.1,
the correction), which the debug assertion in `fixup` allows by name.

The block-in-inline exclusion is a missing feature and not a rule; its receiver is
`#11-block-in-inline-anonymous-block-split` (registered). When that lands, the collectors change and the walk follows.

Within a reached parent, the display filter of `dispatch_inner` stays: block, list item, flex and grid containers
get the orphan wrappers. Inline-block and table-cell containers do not, although an orphan row inside them needs a
table just as much (CSS Tables 3 §2.2.1). That is a defect of today; BX-2 keeps it and BX-4, which rewrites fixup,
is the proposed receiver.

### §4.3 Fixed first: the behaviour BX-2 would otherwise change

PM 1961: BX-2 keeps behaviour, so each wrong behaviour the hoist or the switch would change is fixed before it, in its
own PR, with a red test and the rule that decides it.

| Case | Today | Right, and the rule | PR | Lands before |
|---|---|---|---|---|
| A table made of direct cells is laid out; a script adds a cell; it is laid out again | the reused row is emptied first, so the old cells leave the document, and the row is in the list twice | one row with both cells. CSS Tables 3 §2.2.1 forms the rows from the children there are; layout moves no author node out of the document | **BF-1** | BF-2 |
| An orphan cell inside a `contents` element, beside blocks | the wrapper is inserted at an anchor that is not a child of the parent; the insertion fails, and the cell leaves the document | the cell is in the document once, in an anonymous table | **BF-1** | BF-2 |
| An auto-width `inline-table` with two direct cells, 30px and 70px, in its first layout. The same for orphan table parts in a float, an absolutely positioned box or an intrinsic flex or grid item, for a non-row in a row group and for a non-cell in a row | measured before fixup, both cells count as column 0: 70px. **The next layout of the unchanged page gives 100px** | 100px, both times. Fixup is part of box generation, and sizes are measured on boxes (CSS Tables 3 §2.2.1; CSS Display 3 §1) | **BF-2** | BX-2b |
| A `contents` element or a slot between a column group and its 40px column, fixed layout, 200px | the column is not found: 100 / 100 | 40 / 160. A `contents` element counts as replaced by its contents (CSS Display 3 §2.5), and a slot gives its assigned nodes | **BF-3** (K2) | BX-2c |
| Reads of the parent: a vertical `contents` element between a horizontal block and its Text when an ancestor is shifted; a slotted box in a multicol container; a header group that holds its rows through a slot | the physical parent answers: the shift moves the text on the wrong axis, the multicol container is not found, the header rows are not counted | the box parent: the nearest flat-tree ancestor that is not `contents`. Lines lie on the axis of the block container that laid them out | **BF-4** (K7) | BX-2c |
| `empty-cells: hide`, separated borders. The cell holds only: a `none` element; a comment; an absolutely positioned box; a `contents` element with white space; U+00A0; white space under `white-space: pre`. Or the cell is a shadow host | not empty for the first four; empty for U+00A0 and for `pre`; a shadow host is judged by its light children | a cell is empty unless it has floating content or in-flow content other than white space that was collapsed away (CSS 2 §17.6.1.1). So: empty for the first four; not empty for the last two; a shadow host by its flat children | **BF-5** (with K1c) | BX-2c |
| A block inside an inline, fixed boxes under a transformed inline, boxes past a depth or table limit | not laid out, so not wrapped | **today's output stays.** It is a missing feature or a limit. Draft 2's walk was wrong, and the plan changed instead (§4.2) | none | — |
| A leading `none` element or comment in an inline run | it is the key under which the run is stored, for writer and reader alike | **today's output stays.** The key is not visible. BX-2c moves writer, candidate list and reader together (K9) | none | — |

- **BF-1 is the open slot `#11-anonymous-table-fixup-source-preservation`** (owner Layout; its two reproductions are the
  first two rows, and its trigger is the next change to this code). All three wrapping functions are reduced to one
  rule, `fixup` in the table crate: the wanted runs are computed from the children with the marked wrappers looked
  through, and the tree is written only where it differs. So an unchanged page is not written to, which F5 needs. A
  wrapper then stands where its children were, not at the end, so the same PR applies §2.2.1's steps 1.3 and 1.4:
  otherwise white space would put empty cells between the real ones (PM 1998). BX-4 replaces the writes; the acceptance
  cells stay. §4.1 and class B name the functions as they are on `main`; BX-2b's census runs after BF-1.
- **What BF-1 does for the umbrella's C-xy**: X, Y and W stay in the document. The cell also asks that their DOM parent is
  still the table, so it stays red as a whole until BX-4.
- **BF-2 is the walk of §4.2, called at the start of layout and of the paged entry, with the old calls left in place.**
  Nothing measured can then run before fixup. This needs no second rule for measuring, which BX-2b would have to delete
  again. For the parents the walk visits, the old calls have then been shown to write nothing. BX-2b is still not a
  pure removal (PM 2767): below a left-out table the old calls are the only fixup, so the call in `dispatch_inner`
  stays until BX-4 (§9).
- **BF-3 to BF-5 do not depend on each other**, nor on BF-1 and BF-2. Each edits readers that BX-2c then moves; their
  cells stay.
- **K1c moves from F3's PR to BF-5**: the same function, and one definition of "empty" (§10).
- Slots: BF-1 has one. The others, registered by PM 1981: BF-2 `#11-intrinsic-measured-before-table-fixup`; BF-3
  `#11-table-column-behind-contents-or-slot`; BF-4 `#11-layout-parent-reads-skip-box-tree`; BF-5
  `#11-empty-cells-content-test`.

## §5. The reader population

Input: BX-0's reader census, 108 production lines measured at `ff3b2a2ef`. Between that commit and this base the only
census file that changed is `elidex-style/src/counter.rs`, in class C. BX-2 re-runs the census at its own base.

| Class | Lines | Disposition | Why |
|---|---|---|---|
| A | 48 | 44 move onto the relation; the 4 of `save_descendant_styles` were deleted by the writer-removal PR, an early part of BX-2b (K8; PM 2755) | every other reader in layout, paint and hit test |
| B | 8 | Stays on the projection until BX-4: fixup's own readers | they run before the relation is built and produce what it is built from |
| C | 19 | Stays: the style phase | it runs before box construction (umbrella §5.3) |
| D | 5 | Stays: accessibility | document semantics, by the rule of umbrella §2; L3 reviews |
| E | 22 | Stays: navigation and the shell | loading, focus, labels, animation targets and the consumers of a hit ask about the document, after the hit boundary has mapped the entity |
| F | 2 | Taken by BX-1: `find_roots` in layout and paint. The loop over `root_entities()` in `hit_test_with_scroll` (`hit_test.rs:86`) is a third root read, outside the census's two; BX-1 takes it too. From BX-2c it starts at the view's root | the positive root definition replaces all three |
| G | 4 | The flat helpers leave the public interface. One stays, **private to the fixup module, until BX-4** | fixup runs before the relation exists and reads flattened children (`anonymous_table.rs`, four calls). Every other caller moves in BX-2c |
| total | 108 | | |

**Added to A by the review**: `positioned_subflow_key` (`inline/collect.rs`), which calls `flatten_contents_impl`
directly, so the census's expression does not show it. BX-2c's re-run adds the three helper names to the expression.

Class A by function (number of census lines):

- `elidex-render`: `collect_styled_inline_text`, `find_nearest_layout_box` (parent), `walk` ×3 (child, parent), `multicol_container_writing_mode` (parent), `paint_stacking_context_layers` (order), `is_cell_empty`.
- `elidex-layout-block`: `max_content_width`, `layout_float`, `shift_descendants_inner` ×2 (child, parent), `layout_block_inner` ×2 (child, parent), `save_descendant_styles` ×4, `collect_inline_items_inner`, `reposition_atomic_box`, `participating_children`, `bubble_up`, `layout_absolutely_positioned`, `collect_inner`.
- `elidex-layout-flex`: `layout_flex` ×2 (child, parent).
- `elidex-layout-grid`: `layout_grid` ×2 (child, parent).
- `elidex-layout-multicol`: `layout_multicol` ×2 (child, parent).
- `elidex-layout-table`: `compute_table_fragmentation` ×2 (parent), `collect_all_rows`, `build_cell_grid`, `collect_col_info` ×2, `collect_row_group_infos` (parent), `layout_table` ×2 (child, parent).
- `elidex-layout`: `hit_test_subtree` (parent), `hit_test_sc_layers` ×3 (child, order), `hit_test_non_sc` ×2, `publish_relative_offset`, `layout_root` ×2.

Two consequences:

- **Class B is not in the umbrella's list of classes that stay.** Its members sit in layout crates, so "every reader
  in layout moves" would include them, yet they produce the relation's input. They leave the population in BX-4.
- **Class E includes the five consumers of a hit** that the census marks. They stay on the DOM only because the hit
  boundary maps the entity first; moving the boundary without the mapping would break them.

The members the umbrella asks to see one by one, by the rule of its §2 (does the question come from the document or
from the boxes):

| Reader | Asks | Class |
|---|---|---|
| `elidex-a11y` `tree.rs:49`, `:134`; `names.rs:128` | which elements there are, and their text | D: the flat tree |
| `elidex-a11y` `tree.rs:231`, `:248` | the sectioning ancestor | D: the document tree |
| `app/hover.rs:19` | the ancestors that match `:hover` | E: the document tree |
| `content/form_input.rs` `find_label_ancestor` | the `label` an element is in | E: the document tree |

**Not in the population**: the ancestor walks of the script geometry getters (`elidex-dom-api`
`element/layout_query.rs`, scroll and offset parents). Which ancestor they should read through a slot, and how fresh
the geometry is (X01), are two questions, and neither is BX-2's.

## §6. Where readers disagree today

One entry gives one answer. "Box" below means the relation: assigned and flattened children, in flat-tree order,
with no `display: contents` members.

| # | Readers | Today | The entry's answer | Visible? |
|---|---|---|---|---|
| K1a | `collect_inner`, `publish_relative_offset` | light DOM children, so a shadow host's tree is skipped and an unassigned light child is visited | Box | Not in BX-2: `#11-layout-physical-children-in-shadow-hosts` (F3's PR) lands first |
| K1b | `bubble_up` | the same | Box | **Yes.** F3's PR leaves it out: the positioned-layer plan handles it and waits for BX-3's output. Moving this reader in BX-2 changes the paint and hit order of positioned boxes in a shadow tree |
| K1c | `is_cell_empty` | the same; a cell that is a shadow host is judged by its light DOM children | Box | **Yes**, and not only for shadow hosts: BF-5 |
| K2 | `collect_col_info` | light DOM children of a column group | Box | **Yes**, for a `contents` element or a slot inside a column group: BF-3 |
| K3 | `collect_all_rows`, `build_cell_grid` | not flattened: a `contents` element in a row group or row is one child, which fixup has already put in an anonymous row or cell | the same list | **No.** `wrap_non_matching_children` wraps every child that is neither the wanted kind nor `none`, so after fixup no `contents` element is a direct child of a row group or a row. Flattened and direct lists are equal there, and the `none` children the relation leaves out are skipped by both readers. Below the anonymous cell, block layout reads a flattened list already |
| K4 | `collect_inline_items_inner`, `collect_styled_inline_text`, `collect_inner`, `bubble_up` | a `contents` element is treated as a box: its own style is the parent style for its Text, and a `position` on it opens a sub-flow. `collect_inner` looks through it only for `static`, `relative` and `sticky`; an `absolute` or `fixed` one is collected, the search stops there, and the layout of a `contents` element places no child, so positioned boxes inside it are lost | its children belong to the enclosing box | **Yes.** `position`, with any value, on a `contents` element must have no effect, since there is no box (CSS Display 3 §2.5). The Text's own style must come from its flat-tree parent. The collection passes the style of the element it descends through, so after the move it must look the flat parent up, or the Text loses the style of the `contents` element |
| K5 | `shift_descendants_inner` and its callers' `composed_children` | visits a `contents` element, finds no box to move, goes on to its children | Box | No: the same boxes move |
| K6 | layer-6 sort in paint and hit test (`tree_order_cmp`) | light DOM order, through physical parents | order of the box tree | **Yes** for slotted content: two positioned boxes assigned to slots in the reverse of their light DOM order paint in light DOM order today. CSS 2 Appendix E orders by tree order, and the rendered tree is the flat tree |
| K7 | `multicol_container_writing_mode`, `find_nearest_layout_box`, `shift_descendants_inner` (parent), `compute_table_fragmentation`, `collect_row_group_infos` | physical parent, so a slotted box is asked about its host and not about its slot | box parent | **Yes**, with a slot, and for the shift also with a `contents` element whose writing mode differs: BF-4 |
| K8 | `save_descendant_styles` | every physical descendant, the shadow tree included because it reads raw links, hidden subtrees too | deleted | No: see below |
| K9 | the key and the clear list of an `InlineFlow`: `first_eligible_child`, `positioned_subflow_key`, `collect_inline_items_inner`; its reader `emit_inline_run` | raw children: a leading `none` element or comment is `run[0]`, and so the key | Box: the key is the first member of the run | No, **if all four move in one commit**. A child that is now `none` keeps its old flow. Nothing reads it, and the clear list has the child again when it returns. The test `relpos_subflow.rs` that expects a `none` key is rewritten with them. Cell N6 |

**K8: nothing was left to save (done by the writer-removal PR).** Its one caller was the min-content probe of a grid item. The production writes of a
`ComputedStyle` in the layout crates (`git grep -nE 'insert(_one)?\(.*[sS]tyle' -- crates/layout`, tests left out, at
`d1692a60f`) are the blockify of `collect_grid_items`, which the writer-removal PR (an early part of BX-2b, PM 2755) deletes as a
no-op (§4.1), and those of fixup on its own wrappers, which have run before any probe except below a left-out table
(§4.1, the correction). Flex, which the comment at the call names, passes an
assignment in the input. So the writer-removal PR deletes `save_descendant_styles` and `restore_descendant_styles`, and a cell asserts
that a probe leaves every `ComputedStyle` as it was (R5).

**"Is root", seven readers** (`get_parent(entity).is_none()`): the answers are equal for every dispatched box. Its
box parent is the Document or another box, and its DOM parent is never absent.

**Disposition (PM 1928).** K1b, K1c, K4 and K6 are behaviour changes by the umbrella's §5.4 and are fixed before BX-2,
so that BX-2 can claim neutrality for them. L1 writes the PRs of K1a, K1b with K6, and K4, in this order:

| Item | PR | Slot |
|---|---|---|
| K1a | F3's PR | `#11-layout-physical-children-in-shadow-hosts` |
| K1c | was with K1a; now BF-5 (§4.3) | `#11-empty-cells-content-test` |
| K1b and K6 | one PR: collection and the layer-6 sort have to agree | a cell of `#11-shadow-slot-assignment-flat-tree` (PM 764) |
| K4 | its own | `#11-inline-contents-element-treated-as-box` |

K2 and K7 are BF-3 and BF-4 (§4.3). K3, K5 and K9 move in BX-2c, and K8's reader goes in the writer-removal PR (PM 2755).

### §6.1 `bubble_up` does not have to wait for BX-3 (confirmed, by reading)

The shadow-slot downstream plan (§2 item 3) defers it because "a blind substitution of flattened IDs would omit
intermediate boxes or count generated boxes twice". Taken one at a time:

- **Omitting intermediate boxes** comes from a *flattened* list. `bubble_up` recurses, so it needs the *direct* edges,
  `composed_children`: a slot or a `contents` element is then a step of the recursion, as an ordinary element is
  today. An element has one flat-tree parent, so it is collected once.
- **Counting generated boxes twice** cannot happen while a pair is one marked Text entity with one parent. The
  opposite can: the pair of a shadow host, or of a slot with assigned nodes, hangs under the physical parent and is in
  no composed child list. `bubble_up` and `collect_inner` reach it today only because they walk physical children, so
  an out-of-flow `host::before` is laid out and painted. After a plain switch it is gone until BX-3.

So the reason holds for generated boxes only, and there it is a loss and not a double count. Ordinary elements can be
fixed now. **Requirement on both PRs (K1a and K1b): besides the direct composed children, keep visiting the marked
pair entities among the physical children of a shadow host or an assigned slot**, `::before` ahead of the others and
`::after` behind them. Each PR has a cell for an absolutely positioned `host::before` that is green before and after.
BX-3 removes that branch together with the marker.

**Layer 6 (K6)** follows the same flat-tree edges as collection. Generated siblings appear around projected
children in their originating element's list. Neither painting nor hit testing needs to reconstruct their ancestors.

**K4 reaches `bubble_up` and `collect_inner` too.** `bubble_up` takes a `position` on a `contents` element at face value
and pushes the element into layer 6. `collect_inner` stops at an absolutely positioned or fixed one. Moving it to the
direct composed children (K1a) would keep that stop, and BX-2c would then place the inner box for the first time. So
both belong to K4's PR: they look through a `contents` element whatever its `position`. Cell K4p checks the set that
BF-2's walk visits and the placement; the two ask the same collector, so K4's PR and BF-2 have no order between them.

**`order` (PM 1934): `#11-flex-grid-order-lost-in-layer6-sort`, in the K1b + K6 PR with its own red test.**

Collect one layer-6 list for paint and hit testing (CSS 2 Appendix E). Before descending into a flex or grid
container, open its slots and `display: contents` wrappers and stably order the direct box children (CSS Flexbox 1
§4.3 and Grid 1 §6.5). Skip sorting when all keys are zero. Depth-first collection keeps each descendant at
its item's position even when its own `order` differs. A second DOM sort would lose that position. Collect
in-flow blocks and floats in this order too. For negative and positive levels, stably sort by z-index alone.

**The key is the child's `order` if it is an item, and 0 if it is absolutely
positioned or fixed**: CSS Display 3 §3 treats such a child as having `order: 0` for its painting order. Every child of the
container therefore has a key. With a key for items only, A (item, `order: 1`), B (absolute) and C (item, `order: -1`)
would give A before B, B before C and C before A, and `sort_by` needs a total order. Cells: two positioned items with reversed `order`; one `z-index: 0` and one `auto`
item with reversed `order`; a positioned box inside a static item, where the box's own `order` must change nothing and
the item's must; and the A, B, C above, all with `z-index: auto`: painted C, B, A, whatever `order` B has, and a hit
where they overlap gives A.

## §7. Design

### §7.1 The crate

`elidex-box-tree`, in `crates/layout/`. It depends on `elidex-ecs` and `elidex-plugin` only and holds two modules: the
relation (§7.2, §7.3) and the predicate. `elidex-layout` holds the construction phase, because it sits above the table
and style rules that BX-3 and BX-4 will call from there.

### §7.2 The relation and its writer

| Component | On | Content |
|---|---|---|
| `BoxRelation` (NEW) | each member | the box parent (none on the root) and the ordered box children, as one shared immutable slice |
| `BoxProvenance` (NEW) | each member | `Principal`. BX-3 adds `Pseudo` and `PseudoBoxes`, BX-4 `Anonymous`. The BX-3 producer also writes `BackgroundOwner` so image reconciliation keeps its current input. |
| `BoxStamp` (NEW) | the rendering root | the tree version and the style generation it was built from |

All three types are private to the crate. Reading goes through a view:

- `BoxTree::current(dom)` (NEW) gives a view, or nothing when §7.3 fails;
- on it, `children(e)`, `parent(e)` and `is_root(e)`. `children` hands out the shared slice, so a lookup copies no
  member, and a layout algorithm can keep it while it writes boxes.

Writing is one function, `rebuild(dom, root, build)` (NEW): it gives `build` the writer, checks one parent per member
and no cycle, removes the components from former members, and stamps last. The writer cannot be made anywhere else.

PM 1410's condition 1, "who issues the capability": the crate does, inside `rebuild`, and the construction phase in
`elidex-layout` is its one caller. Cell W1 checks three things over the manifests and sources: no DOM crate depends on
this crate, no other crate re-exports it, and `rebuild` has that one caller.

### §7.3 When a view is valid

| Part of the stamp | What it catches | Where it comes from |
|---|---|---|
| the root is alive and is still `document_root()` | a destroyed or replaced root | existing |
| the tree version | insertion, removal, reparenting, slot assignment, a teardown with a surviving parent or host | the World's one mutation counter, `descendants_version` (`elidex-ecs/src/dom/mod.rs:109`), private today. BX-2c adds one `&self` method that returns it; L3 agreed and reviews it (PM 1952) |
| the style generation | a changed `display` or pair `content` | a counter on the Document (NEW), advanced by the style pass each time it completes |

- **Why the World's counter and not the root's own version.** A node moved to another root, or a subtree destroyed
  after it was detached, need not change the version of this root in a way a reader can tell. The World's counter
  moves for the first. For destruction L3 confirmed it (PM 1952): every destroy that can reach a member moves the
  counter, or the detach before it did. It also moves for changes elsewhere, and then the cost is a rebuild, never a wrong
  answer.
- **One destroy does not move it: that of the Document itself.** `detach` returns early for an entity with no parent.
  So the root row of the table is a condition of its own and not a shortcut (S1b).
- **The counter is compared for equality only.** It wraps, and it also moves for text, attribute and pseudo-element
  changes.
- **The sample stage does not advance it, because it writes nothing box construction reads.** What the sample can write
  is the list in `apply_animated_value`: transforms, sizes, colours and the like, and neither `display` nor `content`.
  It can change `has_transform`, which only the fixup walk reads, in the same pass and after the sample. A test keeps
  this true: it compares that list with the properties construction reads, and fails if one enters both. Whoever adds
  such a property also makes the sample advance the generation (S2b).
- **Limit: style inputs that have not been styled yet.** A view answers for the last style pass. Some inputs change
  without moving either version: the viewport size (an iframe gets `SetViewport`, then a click, before its next frame)
  and the hover and active states. A hit in between reads the old page, as it does today. Receiver:
  `#11-animation-time-only-frame-gate`, which has to know every input of the style pass to skip one; the hit boundary
  then asks the same question. Cell H5 pins today's answer.
- **Limit.** `world_mut()` is public, and a `despawn` through it skips the counter. Only three tests do that today.
  Closing the route belongs to `#11-ecs-component-write-capability` and
  `#11-ecsdom-raw-mutation-primitive-encapsulation`.
- **One query is enough in BX-2.** The umbrella names two: "an input of box construction changed" and "only a pair's
  style or a sample changed". The second keeps the style copies of render-only boxes current. BX-2 creates no such
  box, so it lands the first, and BX-3, the first owner of a copy, adds the second. Every frame runs the style pass
  today, so every frame rebuilds, one that only animates a colour included. Skipping a rebuild is `#11-animation-time-only-frame-gate`'s.
- **In layout** the view exists by V1. Code that finds none there was called without box construction. That is a bug in
  the caller, so it fails at once and does not fall back to the DOM.
- **In paint and hit test** no view means no output for that call; the publishing entry prevents it.

### §7.4 Construction

After fixup and one preparation of the projection, one walk from the root, over the flat tree, with the predicate:

| Met | Member? | Then |
|---|---|---|
| an element, B true | yes, under the nearest member above | walk its children if D |
| an element, B false, D true (`contents`) | no | walk its children, for the same parent |
| an element, both false | no | do not go down |
| a Text that is not marked | yes if its parent draws its children | |
| a marked pair entity | yes if the pair's B, at its place in the child list | |
| a comment, a doctype, a processing instruction | no | |

**One exception, until BX-3.** The pair of a shadow host, or of a slot with assigned nodes, is in no flat child list.
Today its text is not drawn, but an absolutely positioned one is laid out and painted, because the collectors walk
physical children (§6.1). To stay neutral, construction adds such a pair only if it is absolutely positioned, `::before`
first and `::after` last. Adding the in-flow ones too would change a page before BX-3, whose cell C-host-gen this is.

**The limit on nested `contents` elements stays.** Today `flatten_contents_impl` counts them from the container and returns
nothing at `MAX_LAYOUT_DEPTH` (1000), so a block below 1000 nested ones is not laid out, painted or hit. The walk carries
the same count, reset at each member, and does not go below the limit. The style walk's own limit is 10000, so without
this the block would appear. Cell R6 holds the boundary. Changing the limit is
`#11-render-pipeline-recursion-depth-abort`'s.

A control's children are members although block layout does not lay them out: the relation says who has a box by the
predicate, and the early returns stay (the predicate memo, §4.2).

### §7.5 The entry that publishes layout, and the hit boundary

Today a frame is one function, `re_render`. It delivers observer records, runs the focus fixup, which fires events,
then styles, samples, lays out and builds the display list. A hit must not fire a blur event, so it cannot call that.

- **The entry** is the middle part as its own function: style pass, transitions and animations, sample, fixup, box
  construction, layout. It takes its parts and not the pipeline
  (below), the stylesheets among them. The frame and the hit boundary collect them from the
  DOM through one helper; the initial build passes the ones it parsed, as today.
- **The initial build has no animation phase.** It creates the `DocumentTimeline` after its display list. The entry
  runs the animation phase only if the Document has that component. This is a question about the document's state and
  not a mode of the entry, so the initial build keeps its first frame (cell H4).
- **The hit boundary** publishes if there is no valid view or no completed screen geometry, then tests. Its own
  preparation of the projection goes away.
- **Publishing outside the frame has a fixed order.** New layout can move the end of the scroll range, and the offset is
  part of a hit query. Today only the frame recomputes the range after layout. So one function of the pipeline,
  `bring_layout_up_to_date` (NEW), takes the document's scroll state, if it has one, and does: (1) if there is no valid
  view, call the entry; (2) recompute the scroll range; (3) clamp the offset; (4) if it moved, store it in the pipeline
  and tell the script side (today's `echo_viewport_scroll`). **Only then** is the query or a list built. The frame's
  own code for (2) to (4) becomes a call of the same steps, so there is one order. Nothing in it runs a script; a
  `scroll` event is the frame's, as today.
- **A caller of the hit test cannot get the order wrong**: `PipelineResult::hit_test` takes the point and that same scroll
  state, does the steps, and reads the offset itself. It has seven callers today, and each builds the query from an
  offset it read before. Three are in the content thread (wheel, click, move) and one is for an iframe in the same
  process; these four have a scroll state. The other three, two in the single-threaded shell and one in the iframe
  process, pass zero: they have no scroll state, and only step (1) applies.
- **A rebuild of the display list is the second reader of this kind.** `ContentState::re_render` runs the resize and
  intersection callbacks after the frame's layout, and rebuilds the list if an iframe changed. A callback may have
  changed the tree, and then there is no view. **Decision: publish again, then build.** Keeping the finished list would
  lose the iframe, which is the only reason to rebuild. Building on the old geometry would show the new tree at old
  places, and in HTML's *update the rendering* layout is recalculated after resize callbacks too, before painting. The
  entry runs no script, so there is no loop. So one function, `rebuild_display_list` (NEW), does
  `bring_layout_up_to_date`, then builds, and all rebuilds outside the frame go through it.
- **The wheel path.** `handle_wheel` reads the offset and the viewport overflow, hits, scrolls, and patches or rebuilds the
  list. It now brings layout up to date first and reads both after that. Otherwise content that a script just added
  could not be scrolled to: the old range would turn the movement into zero, and the list would not be rebuilt either.
  After shrinking, the old offset would hit another point. The list is patched only if it was built from the current
  layout; if it was not, it is rebuilt by the function above, also when the wheel moved nothing. The pipeline keeps with its list the number of the publication it was
  built from. The early exit on an overflow that does not scroll stays before the hit, as today.
- **Named change.** Like the hit, such a rebuild now shows the page as the callback left it (cell H6). The umbrella's C-neutral names
  both, and only these two: an ordinary frame, with no change between its layout and its list, stays equal to the base.
- **Public target.** L3's note gives the type (`2026-12-hit-public-target-answer-type.md`, `f65a2a57`; it travels in
  this memo's PR). `BoxTree::public_target(member)` (NEW) returns an `Option<PublicTarget>`, and only this crate can make
  one. **Checked against this design, and it fits**: `None` for an entity that is not a member is what a view can say,
  and the walk of BX-2c yields members only. The mapping runs once, at the end of `hit_test_with_scroll`, inside
  `elidex-layout`, and not at `PipelineResult::hit_test`. That suits: both public entries return `HitTestResult`, whose
  field only the mapping can fill, and the shell needs no edge to this crate, which W1 forbids. `PublicBoundary` lands
  with BX-3. Until BX-3 and BX-4 the wrapped entity can be a pair's Text or a fixup wrapper, and the type's doc says so.
- **The paged entry** runs fixup and construction itself and does not publish. On exit it removes the stamp and marks
  the screen geometry invalid, also when it returns early: the print styles are written by then. The existing test
  `a_zero_write_paged_early_return_leaves_the_phase_alone` covers the function in `elidex-render`, which keeps its
  behaviour; the invalidation is one level up, where the print style is written.
- **X01** shares this entry. It is the one entry of PM 1740's contract. Whichever of BX-2a and X01 lands first creates
  it, and the other adds its callers only; there is no order between them (PM 1951).

**Input row for X01's owner: a script read as the third caller.** X01 is the forced flush before a script reads
geometry or style (`#11-forced-style-layout-flush-on-script-read`, owner Layout; its requirements FU-3 to FU-6 are in
`2026-10-content-visibility.md`). Its call has to fit without changing the function:

| What X01's call brings | What the entry therefore looks like |
|---|---|
| Script is running, so the script engine inside `PipelineResult` is borrowed | it takes a struct of the parts it uses: the DOM, the Document, the stylesheets, the CSS registry, the animation engine, the viewport, the engine mode, the fonts, and **the shared transition generation**. That last one is a reference and not a new counter: a parent and its iframes count together, and a counter per document would give two transitions the same number. The steps that are methods of `PipelineResult` today (`reconcile_animation_targets`, `detect_and_start_transitions`, `sync_css_animations`, `apply_active_animations`) take the parts as well. The phases between style and layout read no other field today. `&mut PipelineResult` would shut X01 out |
| It may run several times in one task (FU-6) | the "before" styles of a transition are taken from the World inside the entry, at each call, and are not an argument |
| Forced and frame styles are the same (FU-3) | no flag says who calls. The entry samples at the timeline's current time and does not advance it; advancing stays the frame's |
| No script may run in it | it fires no event and delivers no record. What must fire is queued, as today, for the frame |
| It needs no picture | the display list stays with the frame. The viewport overflow is returned, and the caller stores it |
| The session's pending writes come first (FU-R2) | not the entry's: a caller flushes before it calls |
| The call comes from crates that cannot name the shell (FU-5) | not the entry's: X01 brings the route |

Cell E2 stands in for that caller until X01 lands.

**The named change is a little wider than "a moved element".** Any script change that moves the tree version, a text or
an attribute change included, makes the next hit lay out first. The result is the page as the script left it. Not
covered, as today: a change that moves neither version (§7.3, the limit).

### §7.6 Tests that call a layout algorithm directly

238 calls in the tests of the layout crates and `elidex-render` reach an algorithm without `layout_tree` (count of
matching lines at `375aeb19d`, verified 2026-12-19 via `grep -rnE` for the nine algorithm names over test files; an
upper bound). Many build a tree with no Document. They need a relation before the call. The crate offers one fixture
function, under a `fixtures` feature as `elidex-ecs` has, which builds the relation from a given element.

**Fixup needs the same, one PR earlier.** BX-2b removes table layout's own calls for a table the walk did not leave
out (§9; the call in `dispatch_inner` stays until BX-4, PM 2767), and a test that calls `layout_table` directly then
has no other. So BX-2b brings a fixture function that runs the fixup walk from a given element,
and BX-2c's function calls it first. The two paged stages of `pipeline/page_unit_tests.rs` (layout, then the display
lists) both need the view, so that test goes through the paged entry.

Both functions run the production walks, so a fixture cannot get a shape that a page cannot.

### §7.7 The sweep of old boxes is inherited, with its key

`#11-layout-box-retained-after-display-none` lands before BX-2c (plan `2026-12-screen-layout-publication.md`; conditions
C1 to C4, PM 1909 and 1915). `EcsDom::screen_layout_pass` runs the sweep after layout and before the publish. It takes all
layout output on nodes, not only boxes: the box, the line rectangles of an inline element, the inline flow, the column of
an atomic, the lines of the current column and the multicol record. From every entity it removes what no definitive
placement wrote in this pass. The mark is `LayoutStamp`, one component per entity with the number of the pass. BX-2c was to
replace the mark by membership in the relation. **It does not**, because the two sets differ:

| Entity | Placed in this pass | Member by §7.4 |
|---|---|---|
| a child of a control that went from `display: flex` to `block` | no | yes |
| a child of a `display: table-column` box | no | yes, until BX-4's fixup drops it |

With membership as the key, the box of the first one would stay: the defect the sweep was written for. The mark says
"layout placed it", the relation says "the rules give it a box". These are two facts, so keeping both is no duplicate.
The mark does not go when the two sets are equal either: layout reads its own output inside a
pass, and `EcsDom::output` answers from the mark whether this pass wrote it. Membership cannot say that.

What C1 to C4 give BX-2c: the sweep is one place at the end of layout, inside the entry of §7.5 (C1, C2); readers
already handle an element without a box (C3); output left by print is old by its pass number when the next screen pass
starts, and that pass removes it (C4), which fits the paged entry's exit above. Nothing is missing. Agreed (PM 1955); the umbrella's row BX-2 and its slot row in §5.1
change in this memo's PR.

## §8. Cells

| # | Input | Expected | Part |
|---|---|---|---|
| BF | each row of §4.3 that names a PR | its "right" column; red before | that PR |
| F1 | every fixture of the layout crates, plus the rows below; also: a fixed box in a transformed static inline in a relative block; an inline control that holds an absolutely positioned box; nested tables just below, at and above the depth limit; a row and a cell past the table limits | the parents the walk visits equal the parents of the recorded calls | BF-2 |
| F2 | `<span><div><p style="display: table-cell">`; the same with the `div` in an `inline-block` that holds it as a block child | not wrapped; wrapped. The cell directly in the `inline-block` is not wrapped (§4.2, the display filter) | BF-2 |
| F3 | a `button` with `display: block` and a cell child that holds a block with a cell child; then the `button` becomes `flex`. A second `button` that is `flex` from the start, with a block child that holds a cell | `block`: the direct child is wrapped, the inner one is not. After the change the wrapper of `block` is still there, and the inner one is wrapped too. Second button: a direct cell computes to `block` and gets no wrapper; the cell in the block child gets one | BF-2 |
| F2b | an orphan cell in an absolutely positioned box, whose parent is: a static inline; a `position: relative` inline; a `position: relative` block | wrapped; not wrapped; wrapped | BF-2 |
| F2c | a parsed page, after L1's fix: an orphan cell in an absolutely positioned and in a fixed box whose ancestors are all static | wrapped, on screen and in print; the walk visits both boxes | BF-2 |
| K4p | a relatively positioned block with a `contents` element that is `absolute`, and the same with `fixed`; inside it an absolutely positioned and a fixed box, each with an orphan cell | the inner boxes are collected, laid out and painted as if the `contents` element had no `position`; the walk visits the same set | K4's PR; the walk's half in whichever of it and BF-2 is second |
| F4 | an orphan row in a positioned box, a float, a grid item, a caption, a nested cell | tree and wrappers equal to the base | BF-2 |
| F5 | a page laid out twice; with probes (scroll container, shrink-to-fit) | the second run writes nothing; the old calls write nothing outside a left-out table (BF-2; PM 2767); no tree write from the start of construction to the end of layout (**run again in BX-2c**, where there is a stamp) | BF-2, BX-2b, BX-2c |
| R1 | the umbrella's C-neutral, per reader family of §5 | same sequence and same output as the base. **And** the family calls no accessor of the tree: a source check per crate, with an allowlist of classes B and F. Equal output alone would pass a reader that still reads the DOM | BX-2c |
| R2 | `none`, `contents`, `contents` in `contents`, a slot with and without assigned nodes, a comment between two Texts | the member lists of §7.4 | BX-2c |
| R3 | `<tbody><div style="display: contents"><tr>`, with one and with two rows | geometry equal to the base (K3) | BX-2c |
| R4 | an absolutely positioned `host::before`, and an in-flow one | first: laid out and painted as before; second: absent as before | BX-2c |
| R5 | every probe of the layout crates (the grid min and max, flex, table, shrink-to-fit), with slotted descendants | every `ComputedStyle` equal before and after the whole layout. A write in between, undone before the end, is stopped by the ratchet's kind `style` | the writer-removal PR (PM 2755) |
| R6 | a coloured block below 999 and below 1000 nested `contents` elements in a block; the same with an orphan cell in place of the block | 999: wrapped, laid out, painted and hit; 1000: none of the four, as today | BX-2b (fixup), BX-2c |
| N6 | an inline run whose first child is a `none` element; the same with a comment; then that child shown, and hidden again. In a plain run and in a relatively positioned inline | the run's flow is on its first member and paint consumes it (the fallback path is not taken); no text painted while it is hidden; the right text after (K9) | BX-2c |
| S1 | build; then insert, remove, move to another root, change a slot assignment, destroy one member, destroy a subtree; **and change only a detached tree** | no view after each, the last included (it costs a rebuild) | BX-2c |
| S1b | build; then (a) register another document root while the old one stays alive, and nothing else; (b) destroy the Document, and nothing else | no view. (a) fails if `document_root()` is not compared. In (b) the stamp goes with the entity, so it guards the lookup and no condition of its own | BX-2c |
| S2 | build; then a style pass that changes a `display` | no view until the rebuild | BX-2c |
| S2b | the sample stage alone, outside a frame: a colour; a width; a transform. And the list check of §7.3 | the generation does not move; no property is in both lists | BX-2c |
| S3 | build; then an element **that stays alive** becomes `none`; another is detached; rebuild | inside the crate: neither has a relation or a provenance left | BX-2c |
| S4 | a paged run through the shell that writes nothing (a page of zero area), then a hit | no view and no screen geometry after the run; the hit publishes the screen again | BX-2c |
| H1 | the umbrella's C-hit-stale: move an element by script, then hit | found at its new place | BX-2c |
| H2 | a focused control, still connected, that a script disables; then a hit, with no frame between | the hit fires nothing; the next frame fires `blur`. (Removing it would prove nothing: that reset fires no event) | BX-2c |
| H3 | a hit that starts a transition, then a frame | one transition, not two | BX-2c |
| H4 | the initial build through the entry, with a CSS animation and a transition on the page | styles, boxes and display list equal to the base; the animation starts where it starts today | BX-2a |
| H5 | an iframe gets a smaller viewport that a media query hides an element under, then a click before its next frame | the element is hit, as today (§7.3's limit) | BX-2c |
| H6 | a resize callback that moves an element and adds an iframe, in one frame; and a wheel after a script change, at offset 0 and at another offset | the list shows the element at its new place, and the iframe; never an empty list. The wheel's list is built from the layout its hit published | BX-2c |
| H7 | the page is scrolled to its end. (a) A script adds content, then a wheel down with no frame between. (b) A script removes content, then a wheel, and a click | (a) the offset moves into the new content, and the list shows it. (b) the offset is clamped first, the element under the point at the clamped offset is hit, and `scrollY` read by a script afterwards is the clamped one | BX-2c |
| E2 | a test caller holding the parts only, while the script engine is borrowed, at a fixed time: change a style by script, call the entry twice **for a parent and once for its iframe between the two**, then run a frame | fresh geometry after the first call; one transition start per change; every number of the shared generation given once; no event from any call; the frame's styles equal those of the last call | BX-2a |
| P1 | a `button` with `display: flex` and a child; then `display: block` | first: **the child has a box**; after the change it is gone, although the child is a member | BX-2c |
| W1 | manifests and sources | §7.2, condition 1. **And** `layout_tree` and `screen_layout_pass` have the publishing entry as their only production caller outside their own crates: both are public, and the count of `rebuild` callers does not see them | BX-2c |
| W2 | PM 1393's three counters on L1's intrinsic fixture, N = 16 and 32 | builds: 1 per pass; members copied by lookups: 0 | BX-2c |
| W3 | the umbrella's C-reprepare | rows, order and geometry equal without the preparations inside table layout | BX-2b |

The umbrella's C-none, C-root, C-teardown, C-abs-gen, C-empty-cell and the three accessibility cells apply as written.

**Mutants.** Measure before the walk → BF (the 100px row). Go below an inline element → F2. Take every absolutely
positioned box → F2b. Keep fixed boxes past a transformed inline → F1. Count box depth → F1. Go below a replaced block →
F3. Skip the wrappers just made → F4. Stamp before fixup → F5 in BX-2c. Keep one reader on the DOM → R1 (one per
family). Drop the positioned pair → R4; add the in-flow one → R4. Write a style in a probe → R5. Move the writer of the
flow key and not its reader → N6. Use the root's own version → S1's last case. Leave components on former members → S3.
Compare no root → S1b (a). Use membership as the sweep's key → P1. Let a hit call the whole frame → H2. Give each
document its own generation → E2. Build without publishing → H6. Build the query before the clamp → H7 (b). Keep the old
range → H7 (a). Drop the count of nested `contents` elements → R6. Stop at a positioned `contents` element → K4p.

## §9. Cut (PM 1951)

Three PRs, each with its own gate:

| | PR | Why it can land alone | Waits for |
|---|---|---|---|
| BX-2a | the publishing entry (§7.5): `re_render` and the initial build call one function. No hit change | it has two callers at once | nothing. If X01 has created the entry, BX-2a adds these callers only |
| BX-2b | the rest of the hoist, for the parents the walk visits: table layout's own fixup calls stop running for a table the walk did not leave out (confirmed by PM 2775; the form is BX-2b's plan's), with the re-prepares inside table layout if W3 passes. **Done:** table layout and the measure only read after the walk, except without a walk and for a left-out table and what is below it, which the walk returns as a set. **Not in it (PM 2767, PM 2755):** the call in `dispatch_inner` stays and goes with BX-4, together with the left-out exception, and it is not narrowed; the blockify write and the style save and restore (K8) go earlier, in the writer-removal PR (docs/plans/2026-12-layout-reuse-within-pass.md §9.4) | the seam the umbrella admits. For the parents the walk visits, the calls write nothing after BF-2 (the debug assertion in `fixup`). Below a table one of whose parts is a slot they are the first and only fixup and do write (`in_left_out_table`), so "it removes calls that write nothing" was false as a whole | BF-1, BF-2 (which waits for L1's fix of the initial containing block, §4.2) |
| BX-2c | crate, predicate, relation, stamp, all readers of class A, the hit boundary, the paged entry | readers must not be split over two relations | BX-2a **landed, with the frame and the initial build calling the entry**; BX-2b; BF-3, BF-4, BF-5; PG-1 of the predicate memo, because construction asks about a pair; §10 |

**It is not enough for BX-2c that the entry exists.** If X01 makes it first, the frame and the initial build still lay
out on their own until BX-2a moves them, and a view published by one path would be missing on the other.

**BX-2a and BX-2b have no order.** The hoist runs at the start of `layout_tree` and in the paged entry, in
`elidex-layout` and `elidex-render`. The entry is in the shell and calls `layout_tree`. Neither edits what the other
reads.

The umbrella admitted one seam, the hoist. BX-2a is a second one: no reader of the tree is in it, so the reason against
halves does not apply. The architect passed it on the condition that the entry is PM 1740's single one, which §7.5's
input row answers. The umbrella's BX-2 row records the cut, in the same PR as this memo.

BX-2c stays large: 44 census lines in 7 crates, and the fixtures of §7.6. Inside the PR the commits go crate by crate,
with the fixture function first. The flow key (K9), the paged entry and the display-list function are the places where
more than a call changes.

## §10. Needed from others

| From | What | State |
|---|---|---|
| PM, architect | the cut | adopted, PM 1951 |
| PM | §7.7: the sweep keeps its mark | agreed, PM 1955 |
| PM | who writes BF-1 to BF-5, their slots (§4.3), and K1c's move from F3's PR to BF-5 | answered, PM 1981: Layout writes BF-1 and BF-2, L1 BF-3 to BF-5; all slots registered; K1c moves |
| L1 | an owner for the initial containing block (§4.2), before BF-2 | in work, PM 1995 |
| L3 | the read accessor and what a destroy does to the counter | answered, PM 1952 (§7.3) |
| L3 | the public-target answer type (PM 1406) | `f65a2a57`; passed by the architect, checked here (§7.5) |
| L1 | the sample stage and the style generation (PM 1950) | **no longer a requirement**: the sample writes nothing that construction reads today, and a test watches the two lists (§7.3) |
| CS | PG-1 of the predicate memo, before BX-2c | branch `cs-pg-1` |
| L1 | before BX-2c, in this order (PM 1915): the `InlineClientRects` shift PR, the PR of §7.7, K1a. Then the PRs of K1b with K6, and of K4 (§6) | planned |
| L3 | BX-1, positive roots, before BX-2c | umbrella |

## §11. Where the findings of the reviews landed

Draft 3 (`9f075e4de`):

| Finding | Place |
|---|---|
| 1 the comparison with an absolutely positioned child is circular | §6.1, the key of every child; the A, B, C cell |
| 2 an absolutely positioned `contents` element stops the search | §6 K4 and the paragraph on K4 in §6.1; K4p |
| 3 the limit on nested `contents` elements | §7.4, §3.1; R6 |
| 4 scroll range and offset after publishing for a hit | §7.5, the fixed order and the wheel path; H7 |
| 5 the umbrella's C-neutral | the umbrella's row BX-2, §5.4 and C-neutral; §7.5, named change |
| 6 repeated words | §7.6 |

Draft 2 (`4529e5b26`):

| Finding | Place |
|---|---|
| F1 widths measured before fixup | §4.1's note; §4.3, BF-2; cells BF, F5 |
| F2 a reused row counted twice | §4.3, BF-1 |
| F3 the visited parents | §4.2, rewritten; V1 × V2 and V2 × V4; F1 |
| F4 callers left after the hoist | §5, classes F and G and the line above class A's list; §7.6's fixup fixture |
| F5 K2 and K7 can be seen | §6, K2 and K7; §4.3, BF-3 and BF-4 |
| F6 the empty cell and the flow key | §4.3, BF-5; K9; N6 |
| F7 the shared transition generation | §7.5, the first row of the input table; E2 |
| F8 the tree changes between publishing and painting | §7.5: publish again, the wheel path, the named change; H6; W1 |
| F9 style inputs not styled yet | §7.3, the limit with its receiver and the sample's list; H5, S2b |
| F10 no writer needs the save and restore | §6, K8: deleted in the writer-removal PR (PM 2755); R5 |
| F11 wrong expectations in F2, F3 and H2 | those three cells |
| F12 cells that pass on a wrong implementation, and the start condition | S1, S1b, S3, F5, R1, W1; §9 |
| F13 wording | §3's CSSOM View row; §5's table of single readers and its note on the geometry getters; the umbrella's two sentences |
| FP1 (kept as a check) | P1 looks first that the child has a box |
| FP2 (kept as a check) | S4 runs through the shell; §7.6's last sentence |
