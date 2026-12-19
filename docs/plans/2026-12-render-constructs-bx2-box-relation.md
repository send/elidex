# BX-2: the box relation, its single entry, and fixup's invocation (per-PR plan-memo)

- **Draft 0, incomplete on purpose**, 2026-12-19. Owner: Layout; L3 reviews the accessibility readers and gives the
  answer type. Base: `428263f9d`; code cites were read there unless a line says otherwise.
- Parent: `2026-12-render-constructs-out-of-dom-tree.md`, row BX-2 of §5, with §4, §5.3 and §5.4.
- This draft holds only what does not depend on the shape or home of the box-generation predicate, whose memo is
  under review on its own branch. §8 lists what is missing. Not ready for plan-review.
- Everything here is from reading the code. Nothing was run.

## §0. Results so far

1. **Every fixup write can be invoked before layout** (§4). Fixup reads the tree, the computed `display` and the
   parent's inherited style, and no result of layout. The stop rule of the umbrella's BX-2 row does not fire.
2. **The set of parents fixup visits is not "every container"** (§4.2). Layout never dispatches a block inside an
   inline box, so fixup never runs there today. The hoisted walk has to leave the same parents out.
3. **The readers do not all agree today** (§6). K1 to K8 list the differences, each with the answer one entry gives.
   Four can be seen on a page (K1b, K1c, K4, K6) and are fixed before BX-2 (PM 1928); K3 is open.

## §4. Fixup's invocation

### §4.1 What each write reads

| W-rows | Function | Reads | Reads a layout result? |
|---|---|---|---|
| W1–W5 | `ensure_table_wrappers` | the parent's flat children, their `display`, the pool of marked wrappers, the parent's style | no |
| W6, W7, W9, W10 | `wrap_non_matching_children`, `take_or_create_anonymous` | the children of a row group or a row, their `display`, the pool, the parent's style | no |
| W8, W10, W11 | `find_or_create_anonymous`, the direct-cell step of `layout_table` | the table's flat children, their `display`, the parent's style | no |

Three facts make "once, before layout" equal to "at each dispatch":

- **Layout does not change a `display` that fixup reads.** One production site in the layout crates writes it,
  `collect_grid_items`, and it only blockifies. The style pass already blockified that child: `adjust_display` does it
  for every child whose effective parent is a flex or grid container. The write is then a no-op. BX-2 deletes it, and
  a debug assertion in its place shows the claim during the suites.
- **`display` is not animatable** (`is_animatable("display")` is asserted false in `elidex-css-anim`), so the sample
  between style and layout does not change it either. `apply_animated_value` ignores the property, which its own test
  `apply_unknown_property_ignored` asserts, so a `display` in an `@keyframes` rule does not reach the style.
- **Within a pass, a second run does nothing.** After the first run no orphan is left, so each function returns at
  its "nothing to wrap" test. Probes and repeated dispatches therefore add no tree change today.

Inside one table the order is kept: direct cells into a row (W11), then row groups (W6, W7), then rows. Across
containers, an outer container is fixed before an inner one, which is the order a pre-order walk gives.

### §4.2 Which parents are visited

The hoisted walk visits a parent if layout dispatch would reach it. Read from the code, dispatch reaches:

- the children of the Document;
- block-level in-flow children, floats, and flex and grid items of a container it reached;
- atomic inlines, found through any depth of inline elements;
- absolutely positioned and fixed descendants, through the collection of positioned descendants;
- captions and cells of a table it reached.

It does not reach:

- **a non-atomic block inside an inline element.** `collect_inline_items_inner` takes it as inline content and
  descends, and nothing dispatches it. `<span><div><p style="display: table-cell">` is not wrapped today;
- the content of an element laid out as replaced;
- anything below `MAX_LAYOUT_DEPTH`, or under `display: none`.

The hoist reproduces these exclusions in BX-2, because the umbrella asks for the same wrappers and the same DOM. The
first one is a missing feature (block-in-inline splitting), not a rule: the test for it sits in one place and names
its receiver, so that the later fix removes one condition. Receiver:
`#11-block-in-inline-anonymous-block-split` (registered).

Within a reached parent, the display filter of `dispatch_inner` stays: block, list item, flex and grid containers
get the orphan wrappers. Inline-block and table-cell containers do not, although an orphan row inside them needs a
table just as much (CSS Tables 3 §2.2.1). That is a defect of today; BX-2 keeps it and BX-4, which rewrites fixup,
is the proposed receiver.

## §5. The reader population

Input: BX-0's reader census, 108 production lines measured at `ff3b2a2ef`. Between that commit and this base the only
census file that changed is `elidex-style/src/counter.rs`, in class C. BX-2 re-runs the census at its own base.

| Class | Lines | Disposition | Why |
|---|---|---|---|
| A | 48 | Moves onto the relation | every other reader in layout, paint and hit test |
| B | 8 | Stays on the projection until BX-4: fixup's own readers | they run before the relation is built and produce what it is built from |
| C | 19 | Stays: the style phase | it runs before box construction (umbrella §5.3) |
| D | 5 | Stays: accessibility | document semantics, by the rule of umbrella §2; L3 reviews |
| E | 22 | Stays: navigation and the shell | loading, focus, labels, animation targets and the consumers of a hit ask about the document, after the hit boundary has mapped the entity |
| F | 2 | Taken by BX-1: `find_roots` in layout and paint | the positive root definition replaces both |
| G | 4 | Deleted: the flat helpers | the relation already leaves out `display: contents`; the last caller moves in this slice |
| total | 108 | | |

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

## §6. Where readers disagree today

One entry gives one answer. "Box" below means the relation: assigned and flattened children, in flat-tree order,
with no `display: contents` members.

| # | Readers | Today | The entry's answer | Visible? |
|---|---|---|---|---|
| K1a | `collect_inner`, `publish_relative_offset` | light DOM children, so a shadow host's tree is skipped and an unassigned light child is visited | Box | Not in BX-2: `#11-layout-physical-children-in-shadow-hosts` (F3's PR) lands first |
| K1b | `bubble_up` | the same | Box | **Yes.** F3's PR leaves it out: the positioned-layer plan handles it and waits for BX-3's output. Moving this reader in BX-2 changes the paint and hit order of positioned boxes in a shadow tree |
| K1c | `is_cell_empty` | the same; a cell that is a shadow host is judged by its light DOM children | Box | **Yes**, with `empty-cells: hide` on a cell that is a shadow host. No receiver before BX-2 |
| K2 | `collect_col_info` | light DOM children of a column group | Box | Only for a `contents` element or a slot inside a column group |
| K3 | `collect_all_rows`, `build_cell_grid` | not flattened: a `contents` element in a row group or row is one child, which fixup has already put in an anonymous row or cell | Same, until BX-4: the wrapper is a DOM element with its own box, and its members are the flattened children | **Open.** Today the rows inside `<tbody><div style="display: contents"><tr>` become content of one anonymous cell. The relation would show them as that cell's children, which is the same result, but the chain of readers below the cell has to be checked |
| K4 | `collect_inline_items_inner`, `collect_styled_inline_text` | a `contents` element is treated as an inline element: its own style is the parent style for its Text, and a `position` on it opens a sub-flow | its children belong to the enclosing box | **Yes.** `position: relative` on a `contents` element must have no effect, since there is no box. The Text's own style must come from its flat-tree parent. The collection passes the style of the element it descends through, so after the move it must look the flat parent up, or the Text loses the style of the `contents` element |
| K5 | `shift_descendants_inner` and its callers' `composed_children` | visits a `contents` element, finds no box to move, goes on to its children | Box | No: the same boxes move |
| K6 | layer-6 sort in paint and hit test (`tree_order_cmp`) | light DOM order, through physical parents | order of the box tree | **Yes** for slotted content: two positioned boxes assigned to slots in the reverse of their light DOM order paint in light DOM order today. CSS 2 Appendix E orders by tree order, and the rendered tree is the flat tree |
| K7 | `multicol_container_writing_mode`, `find_nearest_layout_box`, `shift_descendants_inner` (parent), `compute_table_fragmentation`, `collect_row_group_infos` | physical parent, so a slotted box is asked about its host and not about its slot | box parent | Only with slots between a box and the ancestor it looks for. For `compute_table_fragmentation`, a header group that is itself a shadow host never matches its rows today |
| K8 | `save_descendant_styles` | every physical descendant, the shadow tree included because it reads raw links, hidden subtrees too | see below | No, if the answer is right |

**K8 is a question of what may change and not of tree shape.** It saves what a probe can overwrite. Once the
descendants of an item are box descendants, a probe can only lay those out, so the box subtree is the right set. It
also reaches assigned nodes, which the physical walk misses: today a style that a probe overwrites on a slotted
element is not restored.

**"Is root", seven readers** (`get_parent(entity).is_none()`): the answers are equal for every dispatched box. Its
box parent is the Document or another box, and its DOM parent is never absent.

**Disposition (PM 1928).** K1b, K1c, K4 and K6 are behaviour changes by the umbrella's §5.4 and are fixed before BX-2,
so that BX-2 can claim neutrality for them. L1 writes all three PRs, in this order:

| Item | PR | Slot |
|---|---|---|
| K1c | with K1a, its own red test | `#11-layout-physical-children-in-shadow-hosts` |
| K1b and K6 | one PR: collection and the layer-6 sort have to agree | a cell of `#11-shadow-slot-assignment-flat-tree` (PM 764) |
| K4 | its own | `#11-inline-contents-element-treated-as-box` |

K3 is open.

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

**The sort (K6)** needs the flat-tree parent of each ancestor. `flat_tree_parent` answers `None` for exactly those
marked pairs, so the comparison takes their DOM parent, the origin, and places them before or after its children.

**K4 reaches `bubble_up` too**: it takes a `position` on a `contents` element at face value and pushes the element into
layer 6. The fix belongs to K4's PR.

**`order` (PM 1934): `#11-flex-grid-order-lost-in-layer6-sort`, in the K1b + K6 PR with its own red test.** For a flex
or grid container, `collect_sc_participants` sorts by `order`, and then paint and hit test sort layer 6 again by tree
order, which undoes it (CSS Flexbox 1 §4.3 asks for order-modified document order). Dropping the second sort is not
the fix, for two reasons:

- `positioned_auto` and `zero_z` are two lists, and layer 6 interleaves them. Something has to merge them.
- The first sort reads each collected box's **own** `order`. A box that bubbled up from inside an item is not an item,
  so its `order` has no effect; its place is that of the item it is in.

The comparison is one: flat-tree order, except that two boxes under different items of the same container compare by
the `order` of those items first. Cells: two positioned items with reversed `order`; one `z-index: 0` and one `auto`
item with reversed `order`; a positioned box inside a static item, where the box's own `order` must change nothing and
the item's must.

## §8. Missing from this draft

| Part | Waits for |
|---|---|
| §2 coupled invariants, §3 spec coverage map | written with the design sections |
| The relation's components, provenance, stamp and invalidation; the entry's API | the predicate's home and types |
| Box construction's walk and how it asks B and D | the predicate memo |
| How §4.2's "would dispatch" relates to B and D | the predicate memo, and its known finding on `output`, `meter`, `progress` and inline `iframe` |
| The hit boundary and the publishing entry | L3's answer type (PM 1406) and the entry shared with X01 |
| The breadth check: one PR, or the fixup hoist first | all of the above |
| Cells, mutants and the cost counters | all of the above |
