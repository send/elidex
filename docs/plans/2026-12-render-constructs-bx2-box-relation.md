# BX-2: the box relation, its single entry, and fixup's invocation (per-PR plan-memo)

- **Draft 2**, 2026-12-19 (the cut adopted with the architect's condition, PM 1951; L3's answers, PM 1952). Owner:
  Layout; L3 reviews the accessibility readers and gives the answer type. Base:
  `428263f9d` for §4 to §6, `375aeb19d` for §7 on.
- Parent: `2026-12-render-constructs-out-of-dom-tree.md`, row BX-2 of §5, with §4, §5.3 and §5.4. The question "does
  this get a box" is `2026-12-box-generation-predicate.md` ("the predicate memo"), which has passed review (PM 1941).
- Everything here is from reading the code. Nothing was run. §10 lists what needs another lane's answer before code.

## §0. Results

1. **Every fixup write can be invoked before layout** (§4). Fixup reads the tree, the computed `display` and the
   parent's inherited style, and no result of layout. The stop rule of the umbrella's BX-2 row does not fire.
2. **The set of parents fixup visits is not "every container"** (§4.2). Layout never dispatches a block inside an
   inline box, so fixup never runs there today. The hoisted walk has to leave the same parents out.
3. **The readers do not all agree today** (§6). K1 to K8 list the differences, each with the answer one entry gives.
   Four can be seen on a page (K1b, K1c, K4, K6) and are fixed before BX-2 (PM 1928). K3 turns out to need nothing.
4. **The slice is cut in three** (§9, PM 1951): the publishing entry and the fixup hoist, in either order, then the
   relation with its readers.
5. **BX-2 needs one of the umbrella's two style queries, not both** (§7.3). The second one keeps derived copies
   current, and BX-2 has no copy yet.
6. **The sweep of old boxes keeps its own key** (§7.7). The umbrella has BX-2 replace it by membership; that would leave
   boxes the sweep removes today.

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
| V1 × V2 | The walk that calls fixup also changes the tree it walks: it reads a parent's children after that parent's fixup, so it enters the new wrappers |
| V1 × V3 | Fixup's own readers (class B) run before the relation exists and stay on the projection |
| V1 × V4 | The stamp is taken after the last tree write, so a pass never invalidates its own view |
| V1 × V5 | Two phases and two writers: fixup writes the DOM and no relation, construction the reverse |
| V1 × V6 | The predicate is asked after fixup; fixup itself reads `display`, as today, until BX-4 |
| V1 × V7 | The paged entry does not publish, but it runs both phases too |
| V2 × V3 | A parent that dispatch skips is still a member with children: paint reads them today |
| V2 × V4 | Visited parents depend on structure and `display`, both covered by the stamp |
| V2 × V5 | The fixup walk keeps its state in arguments and records nothing in the relation |
| V2 × V6 | "Dispatch reaches it" is not "it has a box": §4.2 is a separate test, in the fixup walk only |
| V2 × V7 | Both entries use the one walk, so print and screen wrap the same parents |
| V3 × V4 | Layout, paint and hit test each ask for the view; a reader that gets none has no fallback to the DOM |
| V3 × V5 | What a reader gets cannot be turned into a write (§7.2) |
| V3 × V6 | A reader does not ask the predicate again; membership is the answer |
| V3 × V7 | A hit first brings layout up to date, then reads the view |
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
| CSSOM VIEW 1 §5 Extensions to the Document Interface | hit testing | the result is an element of the document | the public-target query | ✓ for principal boxes | yes |

**Breadth**: K=4, M=6. The size is in the readers (48 lines in 7 crates), not in the specifications; §9 cuts it.

### §3.1 User-input touch audit

Tree shape, `display` and depth come from the page. Construction and the fixup walk use an explicit stack, so a deep
tree does not overflow the program stack; layout, paint and hit test keep their own depth limits.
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
- absolutely positioned and fixed descendants, through `collect_inner`, **if the box that owns them was itself
  reached**. The collection stops at a closer positioned ancestor and leaves the rest to it;
- captions and cells of a table it reached.

It does not reach:

- **a non-atomic block inside an inline element.** `collect_inline_items_inner` takes it as inline content and
  descends, and nothing dispatches it. `<span><div><p style="display: table-cell">` is not wrapped today;
- **an absolutely positioned child of a relatively positioned inline element.** The collection leaves it to the inline
  element, and that is never dispatched;
- the content of an element laid out as replaced, or that a probe or a paged run leaves out for the same reason;
- anything below `MAX_LAYOUT_DEPTH`, or under `display: none`.

**The replaced element itself is reached.** `dispatch_inner` calls fixup before the layout algorithm returns early, so
the direct children of `<button style="display: block">` are wrapped today, and their own children are not. The walk
does the same: it fixes such an element and does not go below it. To know one it needs today's `is_replaced` of
`elidex-layout-block`, which becomes visible to `elidex-layout` for this one caller. An element with `display: flex`,
`grid` or `table` is laid out as a container also when it is a control, so there the walk goes on.

The walk therefore carries one state down: *dispatched* or *inside inline*. Under a dispatched parent, a child that is
block-level, a float, an item, atomic or absolutely positioned is dispatched; an inline child is *inside inline*.
Inside inline, atomic descendants are dispatched again, and so are absolutely positioned ones unless a positioned box
that was not dispatched lies between them and their container. So the state also says whether the nearest positioned
ancestor was dispatched. A table hands the state to its captions and cells. This state is not B or D of the
predicate: those say who has a box, and the walk asks them first
to leave out `none` subtrees.

**How this is checked:** before the old calls are removed, a test hook records the parents on which they run. The set
of the walk must equal it on every fixture of the layout crates and on the cells of §8. The depth limit counts
differently per algorithm today, so the comparison excludes trees that reach it, and the walk uses the same constant
on box depth.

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
| K3 | `collect_all_rows`, `build_cell_grid` | not flattened: a `contents` element in a row group or row is one child, which fixup has already put in an anonymous row or cell | the same list | **No.** `wrap_non_matching_children` wraps every child that is neither the wanted kind nor `none`, so after fixup no `contents` element is a direct child of a row group or a row. Flattened and direct lists are equal there, and the `none` children the relation leaves out are skipped by both readers. Below the anonymous cell, block layout reads a flattened list already |
| K4 | `collect_inline_items_inner`, `collect_styled_inline_text` | a `contents` element is treated as an inline element: its own style is the parent style for its Text, and a `position` on it opens a sub-flow | its children belong to the enclosing box | **Yes.** `position: relative` on a `contents` element must have no effect, since there is no box. The Text's own style must come from its flat-tree parent. The collection passes the style of the element it descends through, so after the move it must look the flat parent up, or the Text loses the style of the `contents` element |
| K5 | `shift_descendants_inner` and its callers' `composed_children` | visits a `contents` element, finds no box to move, goes on to its children | Box | No: the same boxes move |
| K6 | layer-6 sort in paint and hit test (`tree_order_cmp`) | light DOM order, through physical parents | order of the box tree | **Yes** for slotted content: two positioned boxes assigned to slots in the reverse of their light DOM order paint in light DOM order today. CSS 2 Appendix E orders by tree order, and the rendered tree is the flat tree |
| K7 | `multicol_container_writing_mode`, `find_nearest_layout_box`, `shift_descendants_inner` (parent), `compute_table_fragmentation`, `collect_row_group_infos` | physical parent, so a slotted box is asked about its host and not about its slot | box parent | Only with slots between a box and the ancestor it looks for. For `compute_table_fragmentation`, a header group that is itself a shadow host never matches its rows today |
| K8 | `save_descendant_styles` | every physical descendant, the shadow tree included because it reads raw links, hidden subtrees too | see below | No, if the answer is right |
| K9 | `collect_inline_items_inner`, the list of entities whose old `InlineFlow` is cleared | raw children, `none` ones included | Box, so a child that is now `none` keeps its old flow | No: nothing reads the flow of an entity that is not a member, and the list has it again when it returns. Cell N6 |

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

K2, K3, K5, K7, K8 and K9 move in BX-2.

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

## §7. Design

### §7.1 The crate

`elidex-box-tree`, in `crates/layout/`. It depends on `elidex-ecs` and `elidex-plugin` only and holds two modules: the
relation (§7.2, §7.3) and the predicate. `elidex-layout` holds the construction phase, because it sits above the table
and style rules that BX-3 and BX-4 will call from there.

### §7.2 The relation and its writer

| Component | On | Content |
|---|---|---|
| `BoxRelation` (NEW) | each member | the box parent (none on the root) and the ordered box children, as one shared immutable slice |
| `BoxProvenance` (NEW) | each member | `Principal`. BX-3 adds `Pseudo` and `PseudoBoxes`, BX-4 `Anonymous` |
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
| the style generation | a changed `display` or pair `content` | a counter on the Document (NEW), advanced by the style pass each time it completes and by the sample stage when it writes a value that box construction reads |

- **Why the World's counter and not the root's own version.** A node moved to another root, or a subtree destroyed
  after it was detached, need not change the version of this root in a way a reader can tell. The World's counter
  moves for the first. For destruction L3 confirmed it (PM 1952): every destroy that can reach a member moves the
  counter, or the detach before it did. It also moves for changes elsewhere, and then the cost is a rebuild, never a wrong
  answer.
- **One destroy does not move it: that of the Document itself.** `detach` returns early for an entity with no parent.
  So the root row of the table is a condition of its own and not a shortcut (S1b).
- **The counter is compared for equality only.** It wraps, and it also moves for text, attribute and pseudo-element
  changes.
- **Limit.** `world_mut()` is public, and a `despawn` through it skips the counter. Only three tests do that today.
  Closing the route belongs to `#11-ecs-component-write-capability` and
  `#11-ecsdom-raw-mutation-primitive-encapsulation`.
- **One query is enough in BX-2.** The umbrella names two: "an input of box construction changed" and "only a pair's
  style or a sample changed". The second keeps the style copies of render-only boxes current. BX-2 creates no such
  box, so it lands the first, and BX-3, the first owner of a copy, adds the second. Every frame runs the style pass
  today, so every frame rebuilds. Skipping a rebuild is `#11-animation-time-only-frame-gate`'s.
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
- **The hit boundary**, `PipelineResult::hit_test`, calls the entry if there is no valid view or no completed screen
  geometry, then tests. Its own preparation of the projection goes away.
- **Public target.** The hit entity passes through one query over provenance. L3 writes the answer type next (PM 1952):
  a type that wraps one entity and that only this query can make, in this crate, returned by `PipelineResult::hit_test`
  in place of the raw entity. The DOM boundary is another type and no part of a hit result. The shape gives BX-2c what
  it needs. One thing to write into the type: on a `Principal` box the query is the identity, so until BX-3 and BX-4
  the wrapped entity can still be a pair's Text or a fixup wrapper. "An element of the author" is true of it only then.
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
| Script is running, so the script engine inside `PipelineResult` is borrowed | it takes a struct of the parts it uses: the DOM, the Document, the stylesheets, the CSS registry, the animation engine, the viewport, the engine mode, the fonts. The phases between style and layout read no other field today, checked by listing the fields they use. `&mut PipelineResult` would shut X01 out |
| It may run several times in one task (FU-6) | the "before" styles of a transition are taken from the World inside the entry, at each call, and are not an argument |
| Forced and frame styles are the same (FU-3) | no flag says who calls. The entry samples at the timeline's current time and does not advance it; advancing stays the frame's |
| No script may run in it | it fires no event and delivers no record. What must fire is queued, as today, for the frame |
| It needs no picture | the display list stays with the frame. The viewport overflow is returned, and the caller stores it |
| The session's pending writes come first (FU-R2) | not the entry's: a caller flushes before it calls |
| The call comes from crates that cannot name the shell (FU-5) | not the entry's: X01 brings the route |

Cell E2 stands in for that caller until X01 lands.

**The named change is a little wider than "a moved element".** Any script change that moves the tree version, a text or
an attribute change included, makes the next hit lay out first. The result is the page as the script left it. Not
covered, as today: a change that moves neither version, such as a hover state that has not been styled yet.

### §7.6 Tests that call a layout algorithm directly

238 calls in the tests of the layout crates and `elidex-render` reach an algorithm without `layout_tree` (count of
matching lines at `375aeb19d`, verified 2026-12-19 via `grep -rnE` for the nine algorithm names over test files; an
upper bound). Many build a tree with no Document. They need a relation before the call. The crate offers one fixture
function, under a `fixtures` feature as `elidex-ecs` has, which builds the relation from a given element. It uses the
same walk, so a fixture cannot get a shape that a page cannot.

### §7.7 The sweep of old boxes is inherited, with its key

`#11-layout-box-retained-after-display-none` lands before BX-2c in L1's PR (plan `2026-12-screen-layout-publication.md`,
`80e547fc`, to be revised; conditions C1 to C4, PM 1909 and 1915). At the end of `layout_tree` it removes the box of
every entity that no definitive placement marked in this pass. BX-2c was to replace the mark by membership in the
relation. **It does not**, because the two sets differ:

| Entity | Placed in this pass | Member by §7.4 |
|---|---|---|
| a child of a control that went from `display: flex` to `block` | no | yes |
| a child of a `display: table-column` box | no | yes, until BX-4's fixup drops it |

With membership as the key, the box of the first one would stay: the defect the sweep was written for. The mark says
"layout placed it", the relation says "the rules give it a box". These are two facts, so keeping both is no duplicate.
The mark can go when the two sets are equal, which needs at least BX-4 and IBP-layout. The removal
then belongs to the last of the slices that make them equal.

What C1 to C4 give BX-2c: the sweep is one place at the end of layout, inside the entry of §7.5 (C1, C2); readers
already handle an element without a box (C3); marks left by print are cleared when the next screen pass starts (C4), which
fits the paged entry's exit above. Nothing is missing. This changes a sentence of the umbrella (row BX-2, "to box
membership"); §10.

## §8. Cells

| # | Input | Expected | Part |
|---|---|---|---|
| F1 | every fixture of the layout crates, plus the rows below | the parents the walk visits equal the parents of the recorded calls | hoist |
| F2 | `<span><div><p style="display: table-cell">`; the same with the `div` as `inline-block` | not wrapped; wrapped | hoist |
| F3 | a `button` with `display: block`, then `flex`, with a cell child that itself holds a block with a cell child | `block`: the direct child is wrapped, the inner one is not. `flex`: both | hoist |
| F2b | an orphan cell in an absolutely positioned box, whose parent is: a static inline; a `position: relative` inline; a `position: relative` block | wrapped; not wrapped; wrapped | hoist |
| F4 | an orphan row in a positioned box, a float, a grid item, a caption, a nested cell | tree and wrappers equal to the base | hoist |
| F5 | a page laid out twice; with probes (scroll container, shrink-to-fit) | the second run writes nothing; no tree write from the start of construction to the end of layout | hoist |
| R1 | the umbrella's C-neutral, per reader family of §5 | same sequence and same output as the base | relation |
| R2 | `none`, `contents`, `contents` in `contents`, a slot with and without assigned nodes, a comment between two Texts | the member lists of §7.4 | relation |
| R3 | `<tbody><div style="display: contents"><tr>`, with one and with two rows | geometry equal to the base (K3) | relation |
| R4 | an absolutely positioned `host::before`, and an in-flow one | first: laid out and painted as before; second: absent as before | relation |
| R5 | a probe that overwrites a style on a slotted descendant of a flex item | the style is restored (K8) | relation |
| N6 | an inline child set to `none` and back | no text painted in between; the right text after (K9) | relation |
| S1 | build; then insert, remove, move to another root, change a slot assignment, destroy one member, destroy a subtree | no view after each | relation |
| S1b | build; then destroy the Document, and nothing else | no view. Fails if the root condition is dropped from the stamp | relation |
| S2 | build; then a style pass that changes a `display` | no view until the rebuild | relation |
| S3 | build; destroy an element; create another that reuses its index | the new entity is not a member | relation |
| S4 | a paged run that writes nothing | no view and no screen geometry afterwards | relation |
| H1 | the umbrella's C-hit-stale: move an element by script, then hit | found at its new place | relation |
| H2 | a script change that removes the focused element, then a hit, with no frame between | no event is fired by the hit; the next frame fires what it fires today | entry and relation |
| H3 | a hit that starts a transition, then a frame | one transition, not two | entry and relation |
| E2 | a test caller holding the parts only, while the script engine is borrowed: change a style by script, call the entry twice, then run a frame | fresh geometry after the first call; one transition start in all; no event from either call; the frame's styles equal those of the second call | entry |
| H4 | the initial build through the entry, with a CSS animation and a transition on the page | styles, boxes and display list equal to the base; the animation starts where it starts today | entry |
| P1 | a `button` with `display: flex` and a child; then `display: block` | the child's old box is gone after the pass, although it is a member | relation |
| W1 | manifests and sources | §7.2, condition 1 | relation |
| W2 | PM 1393's three counters on L1's intrinsic fixture, N = 16 and 32 | builds: 1 per pass; members copied by lookups: 0 | relation |
| W3 | the umbrella's C-reprepare | rows, order and geometry equal without the preparations inside table layout | hoist |

The umbrella's C-none, C-root, C-teardown, C-abs-gen, C-empty-cell and the three accessibility cells apply as written.

**Mutants.** Go below an inline element → F2. Take every absolutely positioned box → F2b. Go below a replaced block → F3. Skip the wrappers just made → F4. Stamp
before fixup → F5. Keep one reader on the DOM → R1 (one per family). Drop the positioned pair → R4; add the in-flow one
→ R4. Save only physical descendants → R5. Use the root's own version → S1. Leave components on former members → S3. Drop the root
condition → S1b. Use membership as the sweep's key → P1.
Let a hit call the whole frame → H2.

## §9. Cut (PM 1951)

Three PRs, each with its own gate:

| | PR | Why it can land alone | Waits for |
|---|---|---|---|
| BX-2a | the publishing entry (§7.5): `re_render` and the initial build call one function. No hit change | it has two callers at once | nothing. If X01 has created the entry, BX-2a adds these callers only |
| BX-2b | the hoist of fixup, with the re-prepares inside table layout if W3 passes | the seam the umbrella admits | nothing |
| BX-2c | crate, predicate, relation, stamp, all readers of class A, the hit boundary, the paged entry | readers must not be split over two relations | BX-2a or X01's entry; BX-2b; §10 |

**BX-2a and BX-2b have no order.** The hoist runs at the start of `layout_tree` and in the paged entry, in
`elidex-layout` and `elidex-render`. The entry is in the shell and calls `layout_tree`. Neither edits what the other
reads.

The umbrella admitted one seam, the hoist. BX-2a is a second one: no reader of the tree is in it, so the reason against
halves does not apply. The architect passed it on the condition that the entry is PM 1740's single one, which §7.5's
input row answers. The umbrella's BX-2 row records the cut, in the same PR as this memo.

BX-2c stays large: 48 lines in 7 crates, and the fixtures of §7.6. Inside the PR the commits go crate by crate, with
the fixture function first. K8 and the paged entry are the two places where more than a call changes.

## §10. Needed from others

| From | What | State |
|---|---|---|
| PM, architect | the cut | adopted, PM 1951 |
| PM | §7.7: the sweep keeps its mark, against the umbrella's "to box membership" | **open** |
| L3 | the read accessor and what a destroy does to the counter | answered, PM 1952 (§7.3) |
| L3 | the public-target answer type (PM 1406) | next from L3; BX-2c waits for it |
| L1 | requirement: the sample stage advances the style generation when it writes a value box construction reads | routed by the PM when BX-2c is scheduled (PM 1950) |
| L1 | before BX-2c, in this order (PM 1915): the `InlineClientRects` shift PR, the PR of §7.7, K1a and K1c. Then the PRs of K1b with K6, and of K4 (§6) | planned |
| L3 | BX-1, positive roots, before BX-2c | umbrella |
