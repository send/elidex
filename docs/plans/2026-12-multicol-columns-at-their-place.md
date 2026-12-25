# Lay each column out at its own place

Layout · slot `#11-multicol-nested-block-shifted-per-column` (PM 3099) · draft 8, 2026-12-24, accepted (PM 3130) · main 78bfdaed2, layout read at 991a317f8 (`layout-balanced-column-height`, lands
first). Nothing was run: "read" is from the source, "derived" is worked out.

**Paths**: MC = crates/layout/elidex-layout-multicol/src, LB = crates/layout/elidex-layout-block/src, LAY = crates/layout/elidex-layout/src/layout, RB = crates/core/elidex-render/src/builder, FT
= crates/core/elidex-ecs/src/fragment_tree.rs.
**Words**: a box *spans* if it is in more than one column. **C** is a direct child of the multicol container that spans, **W** a block in C that spans, **P** a paragraph that spans. d = column
width + gap. The *chain* of a column: C, then the box that broke in C, and so on down.

## §1. The defect
`fill_columns_sequential` lays every column out at the place of column 0. `position_column_fragments` (MC/lib.rs:373) then moves the whole subtree of each child by i·d, for every column i that
lists the child. C is listed by several columns, so what is in C moves by the sum: d for two columns, 3d for three (read; derived). The study (`multicol-nested-shift-study.md`) has the table of
forms.

**What must hold** ([spec] css-break-3 §5.1): "Layout is performed per-fragmentainer, with each fragmentainer continuing progress from the breakpoint on the previous". css-multicol-1 §2: the
columns "form the containing block for its non-positioned children".

Two steps, **A then B**; main never holds B without A. In five PRs, in this order: **A1**, how high a broken box is (§4.3);
**A2**, what layout records about columns (§4.1); **A3**, how a broken box is painted and hit (§4.5); **Clips**, a clip does not cut a box contained further out (§4.6); **B**, columns are laid
out at their place and the shift goes. "A" below means A1, A2 and A3. B also records fragments for the block containers below C and turns on painting per fragment for block boxes, for the reasons
in §4.2 and §4.4.

## §2. Coupled invariants
- **P — Place.** Whatever is laid out in column i is written at column i, once.
- **F — Fragments.** The store has one node per column for C, and from B for each spanning block container below it, of the current layout, and no other. A flex, grid or table container below C
  has none (§4.4).
- **R — Records.** Each unbroken part of a spanning box has a record of its one column in this container. From A2 for lines and atomics of a run that breaks, from B for all.
- **H — Height.** The box of a column reaches at least to where its content in that column ends, unless its own size is smaller.
- **D — Drawing.** A clip or an effect of a spanning box acts in each column on what that column holds. No part is painted twice.
- **M — Measuring.** A probe writes neither fragments nor lines nor columns, and removes none.

| Pair | Required intersection |
|---|---|
| P × F | The snapshot is taken after the column is laid out, so it is at its place; nothing moves it by i·d. |
| P × H | None: a height is measured from the start of the box, a place is added when it is written (stack.rs:98). |
| P × D | A clip per column and its content change place **in the same PR** (B). With only one of them, three columns lose all content (§4.4). |
| P × M | A probe places its throwaway boxes too; the last definitive layout writes them again. |
| F × H | The node copies the `LayoutBox` of that column, so H is repaired in the `LayoutBox`, not in the copy. |
| F × D | The painter goes over fragments exactly if the box broke as a block container. |
| R × D | The record, not the position, says under which effects a part is painted. |
| R × container (F) | A record does not name its container. So only one is read: the one that step 2 of §4.1 names, below the innermost broken block box *of this container*. What an inner multicol wrote further in is not looked at, and the layout that broke the box wrote or removed the one that is read. |
| F × M | The container removes its nodes only in a layout that is not a probe, before its first segment. |
| H × D | A clip 0 high hides a column. H lands in A, before any new clip per column. |
| H × M, D × M | None: probes compute the same heights, and painting reads the finished layout. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS BREAK 3 §5.1 Breaking into Varying-size Fragmentainers | layout per fragmentainer | block, line, atomic, float in a column | `fill_columns_sequential`, `column_position` (NEW) | ✗ flex, grid, table: §7 | yes |
| CSS BREAK 3 §4.1 Possible Break Points | monolithic content; `hidden` with an `auto` height is not | `overflow` of each value | not changed; painted per fragment | ✗ `scroll` and `auto` still break, which "may" allows | yes |
| CSS BREAK 3 §5.3 Splitting Boxes | "its content box extends to fill any remaining fragmentainer extent" | broken at a child, in a child, in a line; stated size | `stack_block_children`, `layout_block_inner` | ✗ up to the end of the content: §4.3 | yes |
| CSS BREAK 3 §5.4 Fragmented Borders and Backgrounds: the box-decoration-break property | `slice`, `clone` | first, middle, last fragment | `walk`: the loop exists | ✓ | yes |
| CSS BREAK 3 §5.5 Transforms, Positioning, and Pagination | effects "are applied per fragment" | transform, perspective; relative offset | `walk`, `open_effects` (NEW) | ✗ relative offset, hit testing: §7 | yes |
| CSS MULTICOL 1 §2 The Multi-Column Model | order of columns | ltr; vertical | `column_position` (NEW) | ✗ rtl: §7 | yes |
| CSS MULTICOL 1 §8.1 Overflow Inside Multicol Containers | content "visibly overflows and is not clipped to the column box" | `overflow: visible` on C | `walk`: content once, no clip | ✓ | yes |
| CSS MULTICOL 1 §8.2 Pagination and Overflow Outside Multicol Containers | overflow columns | more columns than `column-count` | `column_position` (NEW) | ✓ | yes |

**Breadth**: K=2 specs, M=8 entries (verified 2026-12-24 by preflight.py; prose from `webref body`). **Split decision**: the pairs in §2 ask for a split; A and B are it.

**§3.1 User-input touch audit.** Page CSS controls sizes, columns and nesting, as today. New: painting goes over the columns of nested boxes; its cost is bounded (§4.5, point 6). The cap of 1000
columns stays.

## §4. PR A: heights, records, effects per column

### §4.1 Which boxes, and who removes them
A2 keeps fragments for C only, as on main. **B** adds those of the block containers below C, for the reason in §4.2. `chain` (NEW, a method of `BreakToken` in LB/lib.rs) is then the one iterator
over a token and the tokens in its `InterruptedChild`. `broken_boxes` (NEW, MC/fill.rs) uses it, and so does `collect_continuation_entities` in RB/paged.rs, in place of its own loop. A column
snapshots the union of the block containers on the token that starts it and the token that ends it; this replaces `carry_midbreak` and `break_out_child`. Each of them was laid out in that column
(read: a resumed child is dispatched first, and a break in a child ends the loop at once, stack.rs:428-448). A token of flex, grid or table is the last of the chain: their items get no
fragmentainer, so nothing in them is broken (read). Below C it gets no fragment (§4.4).

**Basis: a node names its container.** `FragmentNode` gets `container: Entity` (NEW), and the store an index from container to nodes. `remove_made_by(container)` (NEW) removes them.
`layout_multicol` calls it once, before the first segment, if the layout is not a probe. It replaces the loop over direct children (lib.rs:436). *Not per segment*: each segment begins at column 0
and has other children, so a call in `position_column_fragments` would delete the fragments of the segment above a spanner. The painter reads the writing mode of the columns from the
`MulticolInfo` of `container`. `multicol_container_writing_mode` and its test go: it goes up to the nearest `MulticolInfo`, which nobody removes from a box that is no multicol any more (row 31).

Side-store rule of CLAUDE.md: no new store, but a field of a node of `FragmentTree`, which is outside the World because one box has N nodes (FT:5-12).

| Page | Why no old fragment stays | Ground (read) |
|---|---|---|
| a multicol M in C, laid out in column 0, then put off to column 1 | M is laid out again and removes its own nodes first. The outer container removes only its own: nodes of M name M. M returns no token, so it is on no outer chain | lib.rs:310 |
| a probe (balance search, intrinsic size, scrollport pass) | it neither removes nor writes. The definitive layout after it does both | lib.rs:436, :476; LAY/mod.rs:106 |
| an inner box becomes `display: none` | styles do not change inside a pass. The next screen pass starts with `clear()`; no production caller lays out a screen page except through `layout_tree` (`/usr/bin/grep`, 2026-12-24) | geometry.rs:114 |
| a box is removed from the DOM | until the next pass the painter does not reach it: it walks the tree. If it is despawned, despawn leaves the index entry, `ScreenGeometry` asks `contains` first, and `Entity` has a generation, so a new entity does not match. The next pass clears | geometry.rs:248, test `despawned_entity_reads_empty_despite_a_stale_index` |
| a box broke, and the same pass lays the container out higher: whole now | the container removes all its nodes, also those of boxes deep in C | §4.1 |
| **print after screen** | today **they stay**: the paged entry does not clear. A multicol that is a plain block in print keeps its screen fragments, and the painter reads them. A clears the store in `layout_pages_with_tokens`, beside the fixup (after the early return for an empty page) | LAY/mod.rs:557, :428 |

**What layout records.** A component (NEW) in elidex-ecs, "deliberate non-copy" in the clone policy of dom/tree_clone.rs, and a field. `commit_columns` (§5) writes
both, in a layout that is not a probe:
- `InColumn(u32)`. **A run** clears it in one place, in inline/mod.rs behind its call of `collect_inline_items`, in every layout that is not a probe: from every box that `inline_child` calls
  `Atomic` or `Inline`. `Inline` is also a block or a float in a `span`: its text is in the run. The candidate keys that the collection returns already hold each of them, as a child of an element
  of the run. The function itself clears nothing: its other four production callers only read (sizes, `innerText`). Then **A2** writes it on each atomic of a run that
  breaks, from the column that wrote its `LayoutBox`. The carrier names all that the column laid out (`ColumnFlowSlice::atomics`, NEW), also those after the break: a column lays out and packs
  all that is left of the run (inline/mod.rs). So a later column writes over an earlier one, and what is past the cap of 1000 columns has the last column.
- `commit_columns` in A2 first clears it from **all children of C** (after `display: contents` is taken out), then writes the atomics. So an old record of a child that was an atomic and is a
  block now does not stay (test in §6).
- **B** adds the two writers whose first reader is in B. Each child of a broken block box gets it from the child indices of the two tokens, in place of that clearing; **the last column takes
  every child from its first one to the end of the list**, so a child past the cap gets the last column. Each `Inline` box of a run that breaks gets it from the column that wrote its `LayoutBox`,
  the one it begins in. If a run and a child index both name a column, the run wins.
- `column: Option<u32>` (NEW) on `InlineFragment`: a run that breaks gets one `InlineFragment` per column, in place of one with all lines.

[principle] side-store rule of CLAUDE.md: one value per entity, `Send + Sync`, not a VM handle, so a component; no list. The *position* of a box is no record: a margin or a relative offset can
move it to another column.

**The containing block is found again, not recorded.** `containing_box_of` (NEW), beside `layout_positioned_children`, goes up the *node* tree to the first box that owns its positioned
descendants (`owns_positioned_descendants`, or a root): the way up from `collect_positioned_descendants`, through which every formatter finds these boxes. Whether a fixed box has that owner or the
viewport is one function for layout and for readers (`contains_position`). A fixed box goes on up past an owner without a transform to the first transformed one ([spec] css-transforms-1
#transform-rendering; rows 57, 58). Layout does not: it places such a box against the viewport (`#11-fixed-box-in-positioned-box-ignores-outer-transform`, a PR of its own).
`layout_absolutely_positioned` asserts in debug builds that both ways give the same box but for exactly that case, so every test that lays one out checks it, and `#11-layout-physical-children-in-shadow-hosts`, which will change the way down, cannot forget the way up. [principle] What follows
from the tree that layout read is not stored. A record on each such box was built first. On a page with 200 absolute boxes one more component on each, also an unrelated one on main, cost one step
(1.04 times the instructions, 1.07 times the time); a second one cost nothing more. Without the record: 1.00.

**One lookup, in layout.** `column_of(dom, part, container)` (NEW), beside `owns_positioned_descendants` in elidex-layout-block. Painter and hit testing only call it. The rule, stated only here:
1. *Up.* Go up by `flat_tree_parent`, as in-flow boxes are laid out through `composed_children`, to the innermost broken **block** box of this container, B. An absolute or fixed box goes on from
   its containing block E (`containing_box_of`). If E is itself such a box, the answer is that of step 4 for E. If E is `None` or outside all of them, there is no column and no effect.
2. *Down.* Take the child of B on the way: the first box below B that is not `display: contents` (the style, not the tag `slot`: row 43). **If it is block-level, it answers with its `InColumn`**,
   whatever is further in; a flex, grid or table that broke is such a box. If not, the part is in a run: pass over every box that `inline_child` calls `Inline`, whatever its `display`. The first
   `Atomic` answers with its `InColumn`. If there is none, the part answers: a line with its `column`, a box with its `InColumn`, a text in no recorded line with that of the box it is in (rows
   52, 53).
3. *No record there:* the `InColumn` of the child of B. In a run that is whole, only that child has a record, so all that is in a `span` takes the column of the `span` (rows 41, 42).
4. *No record there either*, or a column in which B has no fragment: the column of the last fragment of B. Entries further out use that column too. Until B, the matrix and the perspective of B
   itself were then those of its `LayoutBox`, as on main; with B that box is the last fragment, and PR B deleted this. The number is never an index.

A container in the record would close only the first of three pages: M in C (row 34). In the others the wrong record is of the right container: an inline box around an atomic (row 35), an item of
a block that is now `flex` (row 36).

**Old records.** `InColumn` is read only on a child of B, or on an `Atomic` or `Inline` box in a run of B, and the layout that made B's nodes wrote or cleared those:
- *Past the cap*: written, as above. A whole run past the cap was not laid out: its lines, `LayoutBox`es and records are all old and fit each other.
- *Whole in one column now*, *moved in the DOM*: if the parent is a broken box, cleared (A2) or written (B) by its container, and by the run if it is in one; if not, the parent is not B. *No
  multicol any more*: `clear()` left no nodes, so there is no B.
- A fixed box that layout drops, as in a float, has no `LayoutBox` or an old one. The way up gives the viewport for it: no column and no effect.

### §4.2 Who reads fragments today
`resolved_value_for_element` (`width`, `transform-origin`) and the WPT harness take the first fragment of any box that has one, without `is_consumable`; geometry.rs says the choice must not
depend on it. The painter does depend on it. If A2 recorded W, script would name the origin of the first fragment while the painter still turns W around the last box: worse than main, where they
agree (row 45). So the fragments below C come in B, together with the painter's change, and by the same ground a flex, grid or table container below C gets none in B either: the painter goes on
with its last box (row 54). For C itself script takes the first fragment on main already; that stays until B. A1 makes that fragment as high as its content, so the origin that script reads for C
is right then, where main has one from a box 0 high.

### §4.3 The height of a broken box
**Found for this plan; the study does not have it.** If the break is inside a child, the box's height stops *before* that child (stack.rs:607-617). With blocks in W in C, C is 0 high in every
column but the last. On main nobody sees it on screen, because the last box is the one painted. After B a clip on C would hide all columns but the last. It is
`#11-block-cut-in-child-has-zero-height`, whose trigger fires.

- In `stack_block_children`, `height` for a break inside a child becomes the larger of today's value and where the child's content ends: its `extent`, or if that is `None` the end of its content
  box. In a BFC the floats placed before the break count ([spec] CSS 2 §10.6.7). `overflows` keeps today's value, so no column height and no break changes.
- In `layout_block_inner`, a stated or minimum size of a box that breaks is limited in that column to the larger of where its content ends and the space the box was given (`child_fragmentainer`).
  A smaller size stays. [spec] §5.3: the box extends "to fill any remaining fragmentainer extent" (row 39), and that "contributes progress towards any specified limits". A box that begins lower
  was given the whole column, so it can still stand out by where it begins; on main it stands out by more (its whole stated size).
- §5.3 asks for the same with an `auto` size. That needs the position in the column, which a child does not get: `#11-in-flow-child-fragmentainer-ignores-position` takes that half (text in §7).
  A1 does not take that slot: to give a child the space that is left moves breaks, and what `overflows` counts, on every paged page; A1 moves no break. This changes paper too: a wrapper gets its
  background on every page it is on.

### §4.4 Which boxes the painter goes over
`is_consumable` is true if one node of the box has `consumable`. Its only writer is `position_column_fragments`: true if the box had lines to hand over, so today only for C itself (lib.rs:493): a
paragraph, or a box with blocks *and* a run of direct text that breaks. The painter asks it at RB/walk.rs:225 and :303. If false, it paints one `LayoutBox`.

**A keeps that rule. B changes it** to "the box broke as a block container" (its token has `Block` data). The study turned it on in A. That loses content (derived): C with `overflow: hidden`,
blocks over three columns. After such an A the clips are at 0, d and 2d, and all blocks are still at 3d: nothing is painted. On main the one clip is at 3d too. Ground: §2, P × D. After B a box
with fragments that is not consumable is a flex, grid or table container that is C itself, as on main; below C it has none until its formatter fragments (§7).

| Form of a spanning block | Through the loop once B turns it on? | Can content vanish after B? | Repaired in |
|---|---|---|---|
| plain, as C or as W | yes: walk.rs:349; content once, after the last fragment (:458) | no | — |
| `overflow: hidden`, `clip` | yes: a clip per fragment (:450); main paints all content under every clip, A3 each part under the clip of its column | **yes, if a child breaks**: clip 0 high | A, §4.3 |
| `overflow: scroll`, `auto` | the same: `clips_overflow` is every value but `visible`; no scroll offset of an element is painted | as `hidden` | A, §4.3 |
| `opacity` | yes; it is multiplied into each item, there is no group | no | — |
| `transform`, `perspective` | **no**: one matrix from the `LayoutBox` (:256, :335), before the loop | **yes**: `rotate(180deg)` turns column 0 around the centre of the last column, to the place of a column after it, or off the page | A, §4.5 |
| positioned with `z-index` | yes: a layer of the stacking context calls the same `walk` (:599, :665, :669) | no | — |
| relatively positioned | yes. The fragment has the offset once, its content once per layout, the same distance as on main | no more than on main | §7 |
| rounded corners with a clip | yes; broken corners are squared (:364). The clip has no radii for any box (:453) | no | — |
| P as C | yes, already on main | no | — |
| P in C or W | yes; its lines are joined as those of C are | on main one long line; no | B |
| a list item | the loop, but its marker is drawn before, from the `LayoutBox` (:807) | no; the marker is in the last column | A, §4.5 |
| flex, grid, table that breaks | **no, also after B**: one `LayoutBox`, the last column's; painted like an unbroken child of that column (row 50) | no: all items are laid out in the last column too, at the same distance from the box as on main | §7 |
| any of them on paper | **no**: gate `!ctx.paged` (:223); one clip around all columns | clip: no. Transform: yes, as on screen | A, §4.5 |

### §4.5 What changes in the painter and in hit testing (A3)
**Form: one walk, and each part is painted under the effects of its own column.** *Effects* are the transform and the clip of a consumable box, and its perspective for its children. [spec]
css-break-3 §5.5: "Such effects are applied per fragment"; "calculate a rotation origin for each fragment and independently rotate that fragment around its origin".

1. `walk` on a consumable box draws background and border of every fragment, each under that fragment's transform. Then it dispatches the children **once**. If the box has effects, it does not
   open them there: it adds them to `ColumnEffects` (NEW, elidex-layout-block), a stack with one entry for each broken box around the current one, and in it the matrix, the perspective and the
   clip of each fragment.
2. A **part** is what lies in one column. Before a part is painted, `open_effects` (NEW) asks `column_of` and pushes the effects of every entry *for that column*, outermost first.
   `child_in_transform` stays true for all children of a box with a transform, although the push has moved to the parts. An entry further in than the box that `column_of` names is left out: it
   does not contain the part. Then the part is painted with an empty stack. Parts that follow each other in one column share one push. The back of a turned fragment hides the parts of that column
   only.

   *A box in a line can have its text in another column.* What `inline_child` calls `Inline` (a `span`, or a block in a `span`), and a box with `display: contents`, is an **open** part: the box
   itself is painted in its own column, and what is in it is asked for by itself (rows 38, 52, 53). So the stack is not emptied for it; it gets an entry of its own, with the transform, the clip and
   the perspective of its one `LayoutBox`, and these are opened inside the effects of the column of each line in it. Without that, text that main shows would be lost.

   *A part without a record* (step 4) is under the matrix and the perspective of the `LayoutBox` of B and under the clip of its last fragment. `column_of` says if a column was recorded.
3. What `column_of` answers:

| Part | Its column | Ground (read) |
|---|---|---|
| a nested broken block box | none of its own: each fragment has one, and it goes through its children in the same way | FT node |
| an unbroken child, a float, a whole multicol, and all in them; also if a stacking context further out paints it | step 2: the child's `InColumn`. In the part the stack is empty, so the broken boxes of an inner multicol start anew | stack.rs:306 (floats never break); paint_order.rs:139; lib.rs:310 |
| a line of a run that breaks; its atomics | the `column` (NEW) of its `InlineFragment` | inline_flow.rs:94 |
| the lines of a run that does not break, beside blocks | `InColumn` of the first child of the run; until B step 4 | helpers.rs:46 |
| a relatively positioned or sticky atomic; an inline box itself (its background, its hit area) | step 2, each its own record; without one step 3. What is in an inline box is asked for itself | reconcile.rs:213; boxes.rs:52 |
| flex, grid or table that breaks, and its items | step 2: its own `InColumn`, which its last column wrote, as it wrote all its boxes | §4.4 |
| an absolute box | step 1: the last fragment of its containing block, or the column of that box. As on main; [spec] §5.5 asks for more (draft 5) | block/mod.rs:676 lays it out again in each column |
| a fixed box | step 1: `None`, so no fragment of C clips or turns it (row 30), unless a transformed box contains it, also through a positioned box without a transform (rows 57, 58) | `containing_box_of` |
| the marker of a list item | the first fragment, or the column of the item: a later fragment continues the item ([spec] §5.1) | walk.rs:807 |

4. **Hit testing** (hit_test.rs) keeps one matrix, `cumulative`, along the walk. It takes the same stack and the same `column_of`: for a part, `cumulative` is the product of the matrices of its
   column. It reads no clip on main, so it takes none. So painter and hit testing cannot differ. A consumable box itself is hit in the border box of **each** fragment, under the matrix of that
   fragment; every other box in its `LayoutBox` (row 51).
5. **No strip.** Each part has exactly one column, also if its box begins beside every column, so nothing has to be divided by position, nothing that stands out of its column is cut by an effect,
   and no clip without limits is needed.
6. **The bound.** A child is dispatched by one box only, and a broken box dispatches its children once, not once per column. So by induction each leaf is emitted **once**: with clips, transforms
   or both, and also through a multicol in a multicol. Only backgrounds and borders of a broken box are emitted n times, once per fragment. Pushes: at most one per part and per box with effects
   around it, so parts times depth (`MAX_ANCESTOR_DEPTH`), not a power. The fragments of a box are in successive columns, so the one of a column is found by its index. The way up from a part asks
   for one parent per step; that is one lookup, because layout ends with `prepare_parents_in_columns`. So the cost of a part does not grow with the number of columns.
   Three kinds of part are excepted, and still read all siblings: children of a shadow root or a slot, a `::before` or `::after`, and an absolute box that is placed against a box outside the broken
   one (`#11-flat-tree-parent-without-list-reads-siblings`).
7. **Paper**: the gate `!ctx.paged` and `paged_union_clip` go. Their reason was a store that is not rebuilt per page. After §4.1 it is: each page is laid out, then painted, and a multicol is on
   one page. Each box is still walked once, so counters count as on main ([principle] One issue, one way). [spec] §5.5 wants a turned fragment that crosses a page "sliced at the page breaks", not
   clipped: A3 changes only the origin of each fragment there, so this is as on main (derived).

**The other form**, a pass per fragment, needs the same records and has the same bound. It is not chosen: a `z-index: 1` box of column 0 would go *under* the text of column 1 (row 28), against
the order of a stacking context ([spec] CSS 2 Appendix E), every child is visited n times, and on paper the counters of a nested box would rise n times.

**Until B.** On main a C with blocks and a broken run of direct text is consumable too. Its blocks, floats, plain inline boxes and whole runs stay at the sum until B, so under their own column
they would vanish (rows 37, 38, 44). In A3 they have no record, so step 4 paints and hits them as on main (row 40). B writes the records and deletes the use of the `LayoutBox` in step 4. All
boxes that are not consumable paint as before.

### §4.6 A clip does not cut a box contained further out (PR Clips)
A clip is not applied to a box whose containing block lies outside the clipping box ([spec] CSS 2 §11.1.1). On main `walk` puts every child under every open clip. This is a PR between A3 and B,
because after B the clip of C is at another column and would cut a fixed box that main shows (row 30; in row 56 main cuts it too).

The painter keeps one list of the clips and transforms that are open (RB/clips.rs), each clip with its box: those of `walk` and those of `open_effects`. Before it paints an absolute or fixed box it
goes up from it (`nodes_inside_containing_box`, the rule of `containing_box_of`) until the containing block or the last clip, closes every clip whose box it passes, and opens them again after the
box. Without a containing block it closes all. **An absolute box whose containing block
lies between two clips leaves the inner clip and stays under the outer one.** No clip further out than an open transform is closed: a transformed box contains the boxes in it, so the two stay
nested. A box that is slotted into a shadow tree keeps the clips of that tree and all further out, as on main: `containing_box_of` goes up the node tree, as layout does, and passes a box in the
shadow tree that contains the slotted one (`#11-layout-physical-children-in-shadow-hosts`). A fixed box in a fixed box does not close the scroll offset a second time, as main does: the clips of the
outer one would be opened again at a scrolled place. Hit testing reads no clip and does not change. **Stop rule** (PM 3130): if the production side is expected to be over +150 lines, the coder does
not build it and reports.

## §5. PR B: each column at its place
- `base_column_position` becomes `column_position(ctx, geom, i)` (NEW): the content origin, the block offset, and i·d on the inline axis. The fill passes it as `LayoutInput::offset`. The probe
  for the total height keeps column 0. This is the one place where the offset is written.
- The `consumable` flag follows the token (§4.4), and `ColumnFlowSlice` is taken from every box on the chain, not only C. Painter and hit testing lose only the `LayoutBox` of step 4. The
  fragments below C and the two writers of `InColumn` come in the same commit (§4.1, §4.2). The comments that say "consumable = this column drained a line carrier (`flow_groups` not empty), so
  only a direct child with lines" become false and are rewritten: FT:14-20, :110-125, :367-376, :430-438 and RB/walk.rs:183-221.
- **Lines in a box that moves later.** The lines of P wait in `ColumnFlowSlice` on P until the column ends. A parent can move P in between: margin collapse (`shift_block_children`) and a relative
  offset. The shifter moves an `InlineFlow` but no `ColumnFlowSlice` (read, shift.rs:195), and main never needed it because C has no such parent. `shift_descendants_inner` gets an arm for it, on
  P's own axes. `shift_lines` (NEW) moves a list of lines, for both arms; `commit_columns` moves no line. The carrier stays because the next column lays P out again, which
  clears its `InlineFlow`, and the flow of P is complete only after the last column.
- **Deleted**: the shift (lib.rs:531-560) with `own`, `split`, `atomic_exclude`, `splits_run` and the field `children` of `ColumnFragment`; `shift_descendants_excluding_own_fragments` and two
  parameters of `shift_descendants_inner`; `reposition_midbreak_atomics` and `atomic_repositions`. In `ColumnFlowSlice` one list of names replaces `line_rects` and that of the atomics; only the record of §4.1 needs it.
  `commit_columns` (the name since A2) then only writes nodes, records and lines, and a probe does not call it. `ColumnPlace::recorded` goes with step 4. Whether a broken box is a block container is read
  from `consumable` of its node, in the painter and in `column_of`.

**Atomic inlines.** Finished items are dropped before atomics are laid out, so an atomic's last layout is in its own column (read; the tests below agree). So `reconcile_flows` places the atomics of
a run that breaks at once, as it does for a whole run, and `atomic_repositions` with its move in the container goes. Because the column is laid out at its place, nothing moves them by i·d.

This was tried at 0c33cd21b as a PR of its own before A2, with a move by i·d, on the ground that it changes no value. **Measured: it does.** `fill_columns_sequential` takes the carrier only
from C, so on main the atomics of a run below C, or directly in the container, are never put on their line. While their column is still wrong, an atomic at its place on the line can cover text of
another line in the last column (read). So the change waits for the column places and is a part of B. The pages: `column-fill: auto; height: 100px`, columns 200 wide, one digit (10px) in each
20px line, `A` in line 2 and `B` in line 7, each after the digit, 20 x 20. "Tried" is that change, "Main" is 0c33cd21b.

| Page of B | Main A, B (measured) | Tried A, B (measured) | After B: A, B (in the tests) |
|---|---|---|---|
| `columns: 2`, P in C | (200, 0), (200, 0) | (210, 20), (210, 20) | (10, 20), (210, 20) |
| `columns: 3`, 15 lines, P in C | (600, 0), (600, 0) | (610, 20), (610, 20) | (10, 20), (210, 20) |
| `columns: 2`, the text directly in the container | (200, 0), (200, 0) | (210, 20), (210, 20) | (10, 20), (210, 20) |
| `vertical-lr`, `width: 100px; height: 400px`, P as C with `writing-mode: horizontal-tb` | (20, 10), (20, 210) | (10, 20), (10, 220) | (10, 20), (10, 220); for `B` (10, 120) is right, see below |

In the last page main adds the offset of the column to the inline axis of P, for the lines too, and turns the place of an atomic by the direction of the container. The offset must go by the
container, the place on the line by P; B gives both. That P breaks there is another defect: its ten lines are stacked along the inline axis of the columns and are 200 high, as much as a column has
there, and [spec] css-break-3 §2 says that "fragmentation proceeds according to the block flow direction applied to the fragmentation root". So all of P belongs in column 0 (derived). B does not
repair that: `#11-multicol-breaks-orthogonal-block-along-its-own-lines`.

**Tests that are there**: LAY/tests/multicol_columns/atomics.rs, each with the atomic's box, its child's box and its place on the line; main's values, and the change that was tried kept them. They
are the control for A2 and B: in columns 0, 1 and 2 of three; the first and the last item before the break, and the first after it; two atomics on both sides of the break; static, `position:
relative; left: 7px`, sticky; in a `span`; in a relatively positioned `span`; in a C with blocks after its text; `orphans: 2; widows: 2` moving the atomic's line; `column-fill: balance`;
`vertical-lr`; inside a multicol that was put off to the next column. mid_break_atomics.rs is a control too, but for one fixture:
`multicol_midbreak_atomic_vertical_rl_projects_inline_axis` leaves out the `writing-mode` that its paragraph inherits in a document, so it is a page with mixed writing modes and fails with the
change. B gives its `div` and its `span` `VerticalRl`.

**A2 does not take the names of the atomics from `atomic_repositions`.** That has neither what is past the cap of 1000 columns (§4.1) nor an atomic whose line is in no flow: a static one in a
relatively positioned `span` that has a block child. So the carrier has a list of all atomics that the column laid out. With the first form such a column had no carrier; its line rectangles,
which stay at column 0 on main, stay there in A2 too.

**Number of layouts.** Neither PR adds or removes a layout: B changes an argument, A reads tokens. Test in LAY/tests with `TRACK_CHILD`, `TRACK_TOTAL` and `TRACK_DISPATCHES`: each block of page
2, W of page 4 and P of page 12, with `auto` and `balance`. The first commit of A1 pins the numbers of main; A and B must keep them. Sizes do not depend on the place (stack.rs:98); x may differ
in the last bit, so tests compare it within 0.01.

## §6. Pages and expected values
`column-fill: auto; height: 100px`, columns 200 wide, gap 0, blocks 20 high, unless stated; x and y of the content box. **The column "Main" is measured** at
8b1cd0c6c, as far as layout and hit testing give it: the boxes, the parts in the fragment store, the lines and the hits. The tests are LAY/tests/multicol_columns.rs and multicol_columns/pages.rs;
they hold every row and name what repairs a wrong value. What is painted, how often, and what script reads (row 45) is still derived from these boxes; A3 pins it in RB/tests. The parts of C after A1 are
measured too, and the tests of B hold the values of B; the other values of A are derived. "= main": the content and the painting are unchanged; the parts of C in the store become higher in A1 (§4.3).

| # | Page | Main | After A | After B |
|---|---|---|---|---|
| 1 | `columns: 2`; C, `padding-top: 20px`, nine blocks | x 200 for all | = main | 1-4: x 0, y 20 to 80; 5-9: x 200, y 20 to 100 (0 to 80 with `#11-continued-box-repeats-its-start-edge`) |
| 2 | `columns: 3`; C, fifteen blocks | x 600 for all; extent 800 | = main | x 0, 200, 400, five each, y 0 to 80; extent 600 |
| 3 | `columns: 2`; a 40px block, C with ten blocks | x 200 for the ten | = main | 1-5: x 0, y 40 to 120; 6-10: x 200, y 0 to 80 |
| 4 | row 2, C in two more wrappers | x 600; the parts of C are 0, 0 and 100 high | = main | as row 2; three nodes for each of the three boxes, each 100 high |
| 5 | `columns: 2`; C: a left float 30 x 20, ten blocks | float x 200 | = main | float x 0, y 0; blocks x 0 and 200 |
| 6 | ten blocks in C, 2nd and 7th `position: relative; left: 7px` | x 207, 207 | = main | x 7, y 20; x 207, y 20 |
| 7 | ten blocks in C, the 7th relative; in it `position: fixed; left: 5px; top: 5px` | x 205 | = main | x 5, y 5 |
| 8 | C: a 60px block, a paragraph with an inline-block 20 x 20, six blocks | inline-block x 200 | = main | x 0, y 60 |
| 9 | C: a 40px multicol of two columns whose child spans them, eight blocks | inner fragments x 200, 300 | = main | 0, 100; blocks 1-3 x 0, 4-8 x 200 |
| 10 | row 1 without padding, ten blocks, `vertical-lr`, sizes swapped | y 200 for all | = main | y 0 for 1-5, 200 for 6-10; x 0 to 80 |
| 11 | ten blocks in C, a spanner, ten blocks in a second C | x 200 for all twenty | = main; two nodes for **each** C | in each: x 0 for five, 200 for five |
| 12 | C: a paragraph of ten 20px lines | one painted line | = main | lines 1-5 x 0, 6-10 x 200, y 0 to 80; two nodes for P |
| 13 | ten blocks in C with a background; again `overflow: hidden` | background at x 200; one clip | = main | backgrounds at x 0 and 200, 100 high; two clips, five blocks visible in each |
| 14 | row 4 with `overflow: hidden` on the outer wrapper | one clip, x 600 | = main | clips at x 0, 200, 400, **each 100 high**; five blocks visible in each |
| 15 | row 1 without padding, ten blocks, C `transform: rotate(180deg)` | all turned around (300, 50) | = main. The same with P as C: line 1 at y 80 to 100 of column 0 | block 1 painted at x 0, y 80; block 6 at x 200, y 80 |
| 16 | `columns: 2`; C holds W (`margin-top: 5px`), W holds P (`margin-top: 10px`), eight 20px lines | one line; the box of P at y 15 (`#11-margin-collapsing-double-counts-and-white-space`) | = main; the part of C in column 0 is 110 high, from y 5, by the same slot | W and P at y 10, W 110 high in column 0; its lines at y 10 to 90. Without the arm of §5 they are at y 15 |
| 17 | row 12, C `position: relative; left: 7px` | one line | = main | lines at x 7 and 207. Without the arm: 0 and 200 |
| 18 | three nested `overflow: hidden` boxes, fifteen blocks, `columns: 3` | each block painted once | = main | each block emitted once, in the clips of its column |
| 19 | ten blocks in C, `height: 160px`, background | box x 200, 160 high | in column 0 the node is 100 high (and `FIT_SLACK`) | 100 high at x 0; 160 at x 200 (§7) |
| 20 | paper: the page of `#11-block-cut-in-child-has-zero-height` | no background on pages 1 and 2 | the `div` is 80 high there | as A |
| 21 | paper: a paragraph as C, `overflow: hidden`; the multicol is a block in print | clip around the old screen boxes | the clip of its own box | as A |
| 22 | C, W and one more box in W, each `transform: rotate(180deg)`, `columns: 3`, fifteen blocks | each block once | = main | each block **once**, under three matrices of its column; blocks 1, 6, 11 at x 0, 200, 400, y 80 |
| 23 | row 22, only the outer box turned; again, only the inner one | once | = main | once; the same places as row 22 |
| 24 | row 22, only `overflow: hidden` on C and only the innermost box turned; again, the other way round | once | = main | once; all fifteen visible; the same places |
| 25 | ten blocks in C, `transform: translateY(10px)`; block 1 is 250 wide | x 200, y 10 | = main | block 1 once, whole, x 0 to 250, y 10. P as C with a 250px word: after A3 the same |
| 26 | P as C, `overflow: hidden`, two columns; line 1 is a 250px word | the word emitted twice; its last 50px show through the clip of column 1 | **once, cut at x 200** (§7) | as A |
| 27 | row 22 with a 40px multicol of two columns as first child; its child spans and is turned | each block once | = main | once, also the blocks in the inner columns |
| 28 | P as C, `transform: translateX(0)`; in line 1 an inline-block, `position: relative; left: 200px; z-index: 1` | above the text of column 1 | the same | the same |
| 29 | row 22; in the inner box an absolute box, `top: 0; left: 0` | once | = main | once, under the matrices of the last column, as on main (draft 5) |
| 30 | row 7, C also `position: relative; z-index: 0; overflow: hidden` | the fixed box at x 205, inside the clip of C at x 200 | A3: = main. Clips (done): the same place, under no clip of C | x 5, y 5, painted, under no clip of C |
| 31 | C in M; in C a box E, once a vertical multicol, now a block; W in E breaks, `border: 1px solid` | one box | = main | the borders are cut at top and bottom, not left and right |
| 32 | row 15 with P as C; a link 20 x 20 at the start of line 1 | painted and hit at x 580, y 80 | painted **and hit** at x 180, y 80 | as A. That is an `inline-block`. A plain link: main paints it at 580 and hits it at 380; A3 paints at 180, hits at 380; B both at 180 |
| 33 | C is a shadow host whose block with the `slot` breaks and has `opacity: 0.5`, so that it paints the child itself (§7, last row); slotted, a `position: relative` child in column 0; C turned | x 200, turned around the last box | = main | under the matrix of column 0 |
| 34 | `columns: 2`; C `overflow: hidden`: a 40px multicol M of two columns with a paragraph, line 3 of it with a relative inline-block; then eight blocks | x 300 | = main | x 100, painted: C's column 0, not M's column 1 |
| 35 | P as C, turned; span S from line 1 on; in it, in line 7, an inline-block with a relative box Q | around (300, 50) | under the matrix of column 1, not that of S | as A. The box of S is in the column in which it begins, so its text there hits S, not P |
| 36 | C turned, holds F, once a block that broke, now `display: flex` in a column, still too high for one column | six parts; all items at x 3000, turned around the last box | = main | all items under the matrix of the last column |
| 37 | C `overflow: hidden`: a 40px block with a background, eight lines of direct text | block at x 200, under the second clip | = main | block at x 0, under the first clip. A click at (100, 10): the container on main, C after A3, the block after B |
| 38 | P as C, `overflow: hidden`; in line 1 a relative span with a background | background at x 200, under the second clip | = main | background at x 0, behind its text |
| 39 | paper, 320px pages: a block `height: 600px`, background, seven 50px blocks | 600 high on both pages | 320 high on page 1: to its end, not to 300. After a 100px block also 320, so it stands out by 100 (§4.3). A block around it with `height: auto` is 300 high there | as A |
| 40 | row 37 with `columns: 3`, more lines, C turned, no clip | block at x 600 | = main | block under the matrix of column 0 |
| 41 | `columns: 2`; C `overflow: hidden; position: relative; z-index: 0`: a `span` with a relative inline-block 20 x 20, then nine blocks | inline-block x 200, painted | = main | x 0, y 0, under the first clip: the column of the `span` |
| 42 | C turned: a static `a` with an image 20 x 20, then nine blocks | image painted and hit at x 380, y 80 | = main | painted **and hit** at x 180, y 80 |
| 43 | C turned: in its shadow tree `slot { display: block }` with a relative 20px block as its own content, then nine blocks | around (300, 50) | = main | that block under the matrix of column 0 |
| 44 | C as in row 41: a direct relative inline-block 20 x 20, a 20px block, eight lines of direct text | inline-block x 200, under the second clip | = main | x 0, under the first clip |
| 45 | `columns: 2`; C holds W (`transform: rotate(180deg)`, no border), eight blocks in W; script reads `transform-origin` of W | `100px 30px`; W is turned around the centre of its last box, 60 high | = main, after A2 and after A3 | `100px 50px`, the first fragment; that fragment is turned around its own centre |
| 46 | a list item as P, eight lines, marker outside | marker beside the box in column 1 | beside the box in column 0 | as A. A list item with ten blocks: = main until B, then column 0 |
| 47 | C `perspective: 200px`, ten blocks, the 1st and 6th `rotateX(45deg)` | both seen from (300, 50) | = main | the 1st from (100, 50), the 6th from (300, 50) |
| 48 | P as C, `transform: rotateY(180deg); backface-visibility: hidden` | nothing painted or hit | = main | = main; the same with ten blocks in C |
| 49 | `columns: 2`; C holds W, `border: 1px solid; box-decoration-break: clone`, eight blocks | one box with four borders | = main | two boxes with four borders each. With `slice`: no bottom border in column 0, no top border in column 1 |
| 50 | `columns: 2`; C `overflow: hidden`, not turned, holds a flex column of ten 20px items | six parts; all at x 3000, under the clip there | = main | all in the last of the six columns, x 1000, under its clip |
| 51 | row 13 with blocks 50 wide, a click at (100, 50); row 2, a click at (100, 50) | the container, both times | = main. P as C with short lines, a click beside line 1: P, not the container | C; the third block |
| 52 | `columns: 2`; P as C, `overflow: hidden; opacity: 0.5`, eight lines; in line 1 a `span` with a `div`, `position: relative`, that holds "word" | "word" at x 0, y 0, visible under the first clip | the same, once, under the first clip | as A |
| 53 | row 52, the `span` from line 1 on, the `div` with a background, in line 7 | "word" and background at x 200, y 20, visible | the same, under the second clip | as A: the column of the `div`, not that of the `span` |
| 54 | `columns: 2`; C holds F, a flex column of ten 20px items, `transform: rotate(180deg)` | script and painter both take the last box of F, at x 3000 | = main | one box, all items turned with it in the last of the six columns |
| 55 | no columns: a 100 x 100 block at (0, 0), `overflow: hidden; opacity: 0.5`, in it a box `position: fixed; left: 200px; top: 5px`, 20 x 20 | cut away | A3: = main. Clips (done): painted at x 200, y 5 | as Clips |
| 56 | `columns: 2`; C `overflow: hidden`, ten blocks, the 7th `opacity: 0.5`; in it a box `position: fixed; left: 5px; top: 5px`, 20 x 20 | x 5, y 5, cut away: the clip of C is at x 200 | A3: = main. Clips (done): painted, under no clip of C | x 5, y 5, painted. Without Clips: cut away by the clip of column 1 |
| 57 | `columns: 2`; C as in row 48: a 40px block, `position: relative`, with a box `position: fixed; left: 5px; top: 5px`, 20 x 20; then eight lines of direct text | nothing painted or hit | = main | = main |
| 58 | row 57, C `transform: translateX(10px)` instead | block at x 210; the fixed box at x 215, y 5, painted and hit | = main | both 10px to the right of their layout place |

Rows 2 and 10 also with `column-fill: balance; height: auto`. Rows 5 and 13 to 15 also with `scroll`, `opacity: 0.5` or `z-index: 1` where the form has a clip or a layer. Each row checks how
often every block and line is emitted (once), not only where. Store tests for §4.1, one per line of its table and one per way above. One test sets `InColumn(9)` on a child of a box with two
fragments, and removes it from another: no panic, each is painted once, in the last fragment. One moves a block with an old `InColumn` into a `span` in C: in a run that is whole it takes the
column of the `span`, in a run that breaks its own new one (its text in A3 that of the line). One lays out a C, `overflow: hidden`, with a run that breaks and an atomic X in column 0, then makes
X `display: block` and lays out again: X has no record after A2, and A3 paints it as main does. One has a fixed box in a float, which layout drops: contained by the viewport, no panic. One lays C with 1010 blocks out at
`height: 40px`, then at 20px: the last ten have column 999, not 500 to 504.

**Existing tests.** `p2_excluding_own_fragments_variant_does_not_move_own_box_fragments` goes with its function (B). `paged_consumable_clipping_uses_the_all_column_union_clip` expects two clips
(A). A test that counts the lines of a clipped P in the display list finds n times fewer in A3. `multicol_nested_block_midbreak_gets_no_inline_flow` stays. A test that pins the height of a broken
box may change in A; the coder lists them. The test at MC/tests/mid_break_flow.rs:298 expects one `InlineFragment` with the lines of both columns; A2 changes it to one per column, each with its
own lines. mid_break_flow, mid_break_atomics (but for the fixture named in §5), multicol_columns/atomics.rs, box_fragment
and `line_rects_*` in elidex-shell must not change in B.

**Hit testing, scroll extent, rectangles**

| Reader | After A | After B |
|---|---|---|
| Hit testing (children do not need their parent to be hit) | a P that breaks, and a C with blocks and a run that breaks: hit in each fragment (rows 51, 37); atomics of the run where they are painted now (row 32). Else = main | the content of each column is hit where it is painted, also in a turned box; on main the content of early columns lay under that of the last. C and W are hit in each fragment |
| Scroll extent (far edges of all `LayoutBox`es) | = main | row 2: 600, not 800. No box is further right than on main, so no extent grows |
| `getBoundingClientRect`, `getClientRects`, `offsetLeft` | = main on screen | content and line rectangles right. C and W: the last column's box, at (n−1)·d, not at the sum; the same numbers as on main for two columns, so nothing gets worse |
| IntersectionObserver, ResizeObserver, accessibility bounds, scrolling to a fragment and into view, lazy iframes, clicks in an iframe: one `LayoutBox` each, no transform | = main; sizes after A1 (§4.3) | an unbroken box: its true place. A broken box: its last column's box, at (n−1)·d, not at the sum |

## §7. What stays wrong

| Form | Slot |
|---|---|
| Text directly in the container that breaks: one line | `#11-multicol-direct-inline-flow`, open, Owner L1. Its re-eval date is 2027-01-09. With B it is easier: lines are made at their place |
| Flex, grid, table that breaks | `#11-resumed-flex-grid-table-one-row-per-fragment`, text below |
| Start edges of a continued box | `#11-continued-box-repeats-its-start-edge` (decided, PM 3088; waits to be written into the ledger; its text is in docs/plans/2026-12-flex-baselines.md §8 @ 58113df80) |
| A box that breaks does not fill its column; row 3 stands out by 40 | `#11-in-flow-child-fragmentainer-ignores-position`. To append: "Also css-break-3 §5.3: a broken box ends where its content ends, and should extend to the end of the column or page (docs/plans/2026-12-multicol-columns-at-their-place.md §4.3)" |
| C and W themselves for rectangles and the readers in the last row of §6: only the last column | draft 6. Steps C-3b to C-3d of docs/plans/2026-07-terminal-z-c3a-seam-and-audit-plan.md would do it, but they are not scheduled |
| Static position of an absolute box in a column; vertical-rl and rtl count from the wrong edge | `#11-positioned-static-position-propagation`; `#11-vertical-rl-reversed-block-progression` |
| Absolute box whose containing block spans: in the last column, also with `top: 0; left: 0`. So is a fixed box that a transformed box contains (also `translateX(0)`) | draft 5 |
| Content that stands out of its column in a box that clips (row 26; also a relative offset or an absolute box) no longer shows through the clip of the next column. **The only page on which less is seen than on main** | none, accepted (PM 3107): main is wrong. [spec] css-overflow-3 §3.1: "the box's content is clipped to its overflow clip edge"; css-break-3 §2: each fragment "has its own padding area" |
| Relative offset once per column; stated size counted again in the last column; `column-span: all` deeper than a direct child | drafts 1, 2, 3 |
| A fixed or absolute box in a stacking context that is inside one part (an `opacity: 0.5` block in C): the clip of C around that part cut it, although C does not contain it. Main did the same with every clip | none: done in PR Clips (§4.6), which closes draft 4 (rows 30, 55, 56) |
| A positioned child that is slotted into a host that is a stacking context: painted and hit in no layer | `#11-shadow-slot-assignment-flat-tree`, text below |

Out of scope: a clip has no rounded corners, and `opacity` is multiplied into each item, not applied to a group. That is so for every box, broken or not; these PRs change neither.

Closed by A: `#11-block-cut-in-child-has-zero-height`, `#11-paged-multicol-per-fragment-clip`; to the PM: `#11-paged-fragment-store-hygiene`. Closed by B:
`#11-multicol-nested-block-shifted-per-column`, `#11-multicol-per-fragment-graphical-effects`. Every ID was looked up in the ledger with `/usr/bin/grep`; only
`#11-continued-box-repeats-its-start-edge` has no hit there.

> **Draft 1: `#11-relative-offset-applied-once-per-column`** — Owner Layout, Re-eval-date 2027-02-28. **Defect** (css-break-3 §5.5: fragmentation "occurs before relative positioning", and "Such
> effects are applied per fragment"). `publish_relative_offset` moves all children of a relatively positioned box each time the box is laid out, so what is in an early column moves again for
> each later one. The lines of a paragraph that is itself relatively positioned and breaks are not moved at all. Page: `columns: 3; column-fill: auto; height: 100px`, columns 200 wide, with a
> block `position: relative; left: 7px` that holds fifteen 20px blocks: the first five have an offset of 21, the next 14, the last 7; it should be 7 for all. Main (derived): x 621, 614 and 607.
> **Why not in these PRs**: the function is the same for every formatter, and it would have to know which children this column placed. Trigger: the next PR that changes
> `publish_relative_offset`, or fragments for flex, grid or table.

> **Draft 2: `#11-stated-block-size-counted-again-after-a-break`** — Owner Layout, Re-eval-date 2027-02-28. **Defect** (css-break-3 §5.3: the size used up in a column "contributes progress
> towards any specified limits on the box's block size"). `layout_block_inner` gives the last fragment of a box the whole stated or minimum size. Page: `columns: 2; column-fill: auto; height:
> 100px` with a block `height: 160px; background: red` that holds ten 20px blocks: in the second column the box should be 60 high. Main (derived): 160. **Why not in A1**: the size used so far
> must be carried over the break, where the start edges are carried too; that is one change to the token. Trigger: the PR of `#11-continued-box-repeats-its-start-edge`.

> **Draft 3: `#11-column-span-only-on-direct-children`** — Owner Layout, Re-eval-date 2027-02-28. **Defect** (css-multicol-1 §6.1: "A spanning element may be lower than the first level of
> descendants as long as they are part of the same formatting context"). `split_segments` looks at the container's children only. Page: `columns: 2`, 400px wide, with a block that holds a 20px
> block, a block `column-span: all`, and a 20px block: the spanner should be 400 wide. Main (derived): 200, in a column. **Why not in these PRs**: it changes how the content is cut into
> segments, not where a column is. Trigger: `#11-multicol-fragmentation`, or the next PR that changes `split_segments`.

> **Draft 4: `#11-clip-cuts-boxes-contained-further-out`** — **done in PR Clips (§4.6).** Owner Layout, Re-eval-date 2027-02-28. **Defect** (CSS 2 §11.1.1: `overflow` does not clip a descendant whose containing block is
> the viewport or an ancestor of the clipping box; `webref` has no CSS 2 text). `walk` opens a clip around all children it paints. Page: a 100 x 100 block `overflow: hidden; opacity: 0.5` with
> a child `position: fixed; left: 200px; top: 5px`, 20 x 20: it should be painted. Main (derived): cut away. **Why not in A3**: it concerns every clip on every page, not only broken boxes.
> Trigger: PR Clips of this plan (§4.6), which closes it.

> **Draft 5: `#11-absolute-box-ignores-columns-of-its-containing-block`** (NEW) — Owner Layout, Re-eval-date 2027-02-28. **Defect** (css-break-3 §5.5: "Both the coordinate system and
> absolutely-positioned boxes belonging to a containing block will fragment across fragmentainers in the same fragmentation flow as the containing block"). An absolute box is laid out again in
> each column of its containing block, against the box of that column; the last one stays. The exemption in §5.5 is only for a box that itself spans a break and whose start depends on where the
> content breaks. Page: `columns: 2; column-fill: auto; height: 100px`, columns 200 wide, with a block `position: relative` that holds ten 20px blocks and a box `position: absolute; top: 0;
> left: 0`, 20 x 20: it should be at x 0. Main (derived): 200. **Why not in these PRs**: the box must be laid out once, against all fragments together; main is wrong at the same place. Trigger:
> B lands; then all fragments of the containing block are recorded at their places.

> **Draft 6: `#11-one-box-readers-of-a-broken-box`** (NEW) — Owner Layout, Re-eval-date 2027-02-28. **Defect** (cssom-view-1 §6, `getClientRects()`: "one for each box fragment"). The rectangles
> of an element, IntersectionObserver, ResizeObserver, accessibility bounds, scrolling into view and to a fragment, lazy iframes and clicks in an iframe read one `LayoutBox`, for a block that
> breaks that of its last column. Page: `columns: 3; column-fill: auto; height: 100px`, columns 200 wide, with a block that holds fifteen 20px blocks: `getClientRects()` of it should give three
> rectangles, at x 0, 200 and 400. Main (derived): one, at x 600. **Why not in these PRs**: each reader has its own specification for several boxes, and none gets worse. Trigger: B lands, or
> the first of the steps C-3b to C-3d is scheduled.

> **To append to `#11-resumed-flex-grid-table-one-row-per-fragment`**: "In columns all items are laid out again in the last column, and one box is painted. Page: `columns: 2; column-fill: auto;
> height: 100px`, columns 200 wide, with a flex container `flex-direction: column` of ten 20px items: items 1 to 5 should be at x 0, 6 to 10 at x 200. Main (measured): all at x 3000, y 0 to 180, in six columns.
> Closed when each item is in its own column and the container has one box per column. Then a container below the first level also gets a fragment per column in the store; until then it has
> none, so that script and painter read the same box. Trigger, in place of 'the next PR on fragmentation': K2, or the next PR that changes `fragment_row_flex`, `fragment_column_flex`,
> `compute_grid_fragmentation` or `compute_table_fragmentation`."

> **To append to `#11-shadow-slot-assignment-flat-tree`** (Owner L1), which has the sibling, "the host is not a stacking context" (PM 764), with the same cause, `bubble_up` going through the
> node tree: "Cell: a host that *is* a stacking context (`opacity: 0.5`), in its shadow tree a `div` with a `slot`, and a slotted child `position: relative; background: red`, 20 x 20. It should
> be painted and hit (css-shadow-1 §4.1, the flat tree); main (derived): neither, because `paint_non_sc` leaves the child to the stacking context, which has not collected it."

## §8. Commits, files, size, order

| PR | Commits | Files | Production / tests (estimate) | Review |
|---|---|---|---|---|
| **A1** | 1. this plan, and the pages at main's values, and the layout counts: measured values replace the derived ones in §6, and the commit lists the pages that differ. 2. the height (§4.3). Closes `#11-block-cut-in-child-has-zero-height` | LB/block/mod.rs, block/children/stack.rs; tests | +40 −10 / +200 | the PM |
| **A2** | 1. `container`, removal, the paged clear, the writing mode from `container`. 2. `InColumn` on atomics, `InlineFragment.column`, `containing_box_of`, `column_of`, each with its tests. Nothing else reads them yet: painting changes only in print after screen | FT; elidex-ecs components/, dom/tree_clone.rs; LB/positioned/mod.rs, layout.rs, inline/mod.rs, collect.rs; MC/lib.rs, tests/mid_break_flow.rs; LAY/mod.rs; RB/walk.rs; the allowlist | +170 −80 / +240 | the PM reads the diff |
| **A3** | 1. `column_of` says if a column was recorded and if the part is open. 2. `ColumnEffects`, painter and hit testing **in one commit**. 3. paper (§4.5, point 7) | LB (`ColumnEffects`, `column_of`); RB/columns.rs (NEW), mod.rs, walk.rs, inline.rs, inline_flow.rs, transform.rs; crates/layout/elidex-layout/src/hit_test.rs | +1001 −275 / +1793 (measured) | code gate, over the records of A2 too |
| **Clips** | the list of open clips and its use for absolute and fixed boxes (§4.6), rows 30, 55 and 56, one page with the containing block between two clips. Closes draft 4 | RB/clips.rs (NEW), walk.rs, columns.rs, mod.rs, paged.rs (the new field); LB/positioned/layout.rs, mod.rs; RB/tests | +168 −92 / +151 (measured) | the PM reads the diff |
| **B** | 1. the place, the flag, the fragments below C, the two writers of `InColumn`, the lines of the chain and the atomics on their lines (§5), together. 2. deletions and comments | MC/fill.rs, lib.rs; LB/lib.rs, positioned/mod.rs (`column_of`), `ColumnEffects`, block/children/shift.rs, mod.rs, helpers.rs, stack.rs, block/mod.rs, inline/mod.rs, reconcile.rs, pack/boxes.rs; elidex-ecs components/inline_flow.rs; RB/paged.rs; hit_test.rs; comments in FT and walk.rs; the allowlist | +377 −1004 / +424 −419 (measured; about 150 of the added lines are comments, which the estimate of +190 left out) | code gate |

Every PR that adds or moves a reader of `LayoutBox` updates `.claude/tools/layout-box-reader-allowlist.tsv`.

**Order** (no file is over 1000 lines; commit 1 of B is one commit because of P × D and §4.2): the balanced-height PR → **A1 (on main as e040d65fb) → A2 → A3 → Clips → B** → FB-1 of the baseline plan. These
run beside the grid PRs. A3 comes directly after A2, with no other multicol PR between (PM 3125). FB-1 changes no file here; FB-M changes other lines of `layout_normal_segment` and comes after. A
branch that lands in between and changes block/mod.rs or stack.rs is merged into A1. Before A2 and before A3 their file lists are read again against main: #1234 (334003f29) changed the painter
(`DisplayItem::Text` holds `font: FontData`, and there is no `font_cache` argument any more).

**Rejected** (PM 3099): shifting only the range between two tokens, and a list of the entities placed in each column. **Rejected here**: turning painting on in A only where no box of the chain
clips. Backgrounds would leave their content over three columns, and B would delete the rule again.

**The PR text of A2 says**: "No page is worse while only this PR is there. Only print after screen changes, and where `box-decoration-break: slice` cuts the borders and the background of a
paragraph that breaks between columns, if going up the node tree from it finds another multicol, or what is left of one, before its own container, and that has another writing mode. There are two
such pages: a box with `display: contents` between them that was a multicol before, and a container in a shadow tree into which the paragraph is slotted. Main cuts along the wrong axis there." **That of A3 says**: "In a box with `overflow` other than `visible` that spans
columns, content that stands out of its column is now cut there; it no longer shows through the clip of the next column (row 26). A fixed box in a box that spans columns and has a transform that changes nothing, such as `translateX(0)`, now scrolls with it, as layout and hit testing have it." **That of B says**: "This PR makes no page worse." Confirmed:
the form of §4.5 (PM 3107); the cut into A2 and A3 (PM 3125); the fragments below C in B, not in A, for the reason in §4.2, and PR Clips (both PM 3130, which corrects PM 3099).
