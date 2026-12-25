# A layout pass leaves only what it made, and reads only what it made

L3 writes, Owner Layout · closes `#11-layout-box-retained-after-display-none` and `#11-inline-relayout-box-staleness` · one PR (PM 3451) · code read at main 8db5b1ccc · Layout's conditions C1 to C4 (PM 1909) are binding · [BX-2 §7.7](2026-12-render-constructs-bx2-box-relation.md) inherits the sweep with its mark · [P2-D §4](2026-12-shadow-slot-downstream-integration.md) owns the later CSSOM change for an iframe's document.

Changed against 80e547fc8: the rule now covers every component that layout writes on a node, not boxes alone; the mark is the pass number that main already has (#1120), extended, and no second marker; six defects found by reading (L-A to L-F) are acceptance rows.

## §0. Decisions

1. **The rule.** At the end of a screen pass a node holds only layout output that a definitive placement of this pass wrote. Inside a pass, layout reads and moves only output written in this pass. A pass over unchanged inputs gives the result of the pass before.
2. **One mark, two facts.** `ScreenGeneration` alone is not enough. A reader in the middle of a pass needs "written in this pass, by a probe or not", because a probe reads its own scratch boxes. The sweep needs "the value that is there was written by a definitive placement", because a box that only a probe wrote must not be published. One component per node, `LayoutStamp` (NEW), carries the pass number and both facts as two bit sets with one bit per output type. It replaces `ScreenGeneration`. There is no mark per component type and no separate insert or removal of a mark.
3. **One mechanism for all six output types** (§1.1). The pass number is the logical clear of all node output, as `clear` of `FragmentTree` is for fragments. The sweep makes that clear physical for the readers that run after the pass.
4. **A probe that writes over or removes a placed value takes the placed bit away, and a probe never moves a placed value** (§1.0). The value is scratch now. A later definitive placement sets the bit again. So scratch is never published; a layout that ends on a probe loses the box and a test sees it (cell K3), where main publishes the probe's position. `sweep_output` holds `debug_assert_eq!(demoted, 0)`, so every test that lays out a screen page (layout, render, shell) checks that no layout ends on a probe, not the pages of §4 alone. CI runs no WPT pages today.
5. **Paged layout starts a pass of its own, and its output is never swept** (C4). `layout_pages_with_tokens` calls `begin_layout_pass` (NEW) where it clears the fragments today, after the early return for an empty page area, and then removes all output of earlier passes with `sweep_output`: nothing is placed in the new pass yet, so everything is old. So neither layout nor paint of a printed page reads screen output. The pages of one run share the pass number, as `layout_page_entry` lays them out again. The next screen pass sees print output as old: nothing has to clear marks at screen entry.
6. **The filter in `collect` of `ScreenGeometry` goes.** After the sweep an old box does not exist, so the seam needs no second rule. `screen_geometry()` stays the seam for readers outside layout.
7. **Removals inside a pass stay** (`clear_inline_flows`, the `InColumn` and `ColumnFlowSlice` removals, `drop_unplaced`, the one-line case in `assign_inline_layout_boxes`). They replace output between two measurements of one pass. The sweep is the one place that removes what a pass did not make.

8. **Two readers in layout lived on old output and get their value in this pass first**, or the reading function would make them worse than main: a flex item's baseline and a broken table's bottom caption (§1.4).

Principles: the facts are a counter, a component and one query at the end of the phase (ECS-native first); one writer, one reader and one remover for six types (One issue, one way); no reader repairs old output by a filter of its own (no reactive fix).

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/core/elidex-ecs/src/dom/layout_output.rs` (NEW) | `LayoutOutput` (NEW) | trait with one bit per type; its six `impl` lines are the list of §1.1 |
| same | `LayoutStamp` (NEW), private | `{ pass: u64, written, placed, demoted }`; the three sets are one byte each |
| same | `Placement { Probe, Definitive }` (NEW) | what a writer says about its write |
| same | `layout_output_types` (NEW) | the type ids of the six types, of the stamp and of `CheckedPrefix`, for the census (§1.1) |
| same | `EcsDom::begin_layout_pass` (NEW) | advances the pass number and clears the fragments; the only place that does either |
| same | `EcsDom::put_output` (NEW) | writes value and stamp as one bundle; replaces `set_layout_box` and the raw inserts of the other five types |
| same | `EcsDom::output`, `output_mut`, `take_output` (NEW) | the reading function: `Some` only if the stamp says "written in this pass"; `output_mut` replaces `layout_box_mut`; `take_output` removes the component in any case and replaces `remove_layout_box` and the raw removals. `output_mut` and `take_output` also take a `Placement` |
| same | `EcsDom::sweep_output` (NEW), `SweepCounts` (NEW), `EcsDom::last_sweep` (NEW) | for each of the six types one query: remove the component where the stamp is of an earlier pass, is missing, or lacks the placed bit; then remove stamps of earlier passes. Counts: visited; `stale` (removed, of an earlier pass); `scratch` (removed, written in this pass by probes only); demoted |
| `dom/geometry.rs` | `screen_layout_pass` | `begin_layout_pass`, the closure, `sweep_output`, publish. `set_layout_box`, `layout_box_mut`, `remove_layout_box`, `ScreenGeneration` and the filter in `collect` are deleted |
| `dom/mod.rs` | field `screen_generation` | renamed `layout_pass`; `published_screen_generation` keeps its name and meaning |
| `elidex-layout-block/src/lib.rs` | `LayoutInput::placement`, `LayoutEnv::placement` (NEW) | `is_probe` as a `Placement`; `empty_container_box` gains the parameter |
| `elidex-layout/src/layout/mod.rs` | `layout_tree`, `content_extent`, `layout_pages_with_tokens` | the extent is computed after the bracket returns, from swept output; paged entry per §0.5 |
| `crates/script/elidex-js/src/vm/test_helpers.rs` and test files that write boxes | fixtures | `put_output(.., Definitive)`. Outside a pass it stamps the current number; readers outside layout read the component as today |
| `.claude/tools/layout-box-reader-trip-wire.sh` and its allowlist | wire #5 | names the six types and the new file as the write path; one control sample per type; allowlist regenerated |

All output writes, by any type, invalidate the phase as box writes do today. The sweep is in `screen_layout_pass`, after the closure and before the publish, so no publisher can leave it out. This is one step later than "the end of the closure" in Layout's review; the place is still the one entry, and what counts as placed is still said by layout at each write. Layout has agreed (12-25). The umbrella asked for one place in a rendering crate; it is in `elidex-ecs`, because the bracket that publishes the pass is there.

### §1.0 What an operation does to the stamp

A stamp of an earlier pass counts as three empty sets: the first write or removal in a pass starts it anew.

| Operation | written | placed | demoted |
|---|---|---|---|
| `put_output`, probe | set | cleared | set if it was placed, else unchanged |
| `put_output`, definitive | set | set | cleared |
| `output_mut`, probe | gives a value that is written and not placed; nothing changes. A placed value is not given | | |
| `output_mut`, definitive | gives a written value; nothing changes | | |
| `take_output`, probe | cleared | cleared | set if it was placed, else unchanged |
| `take_output`, definitive, also when there is no component | cleared | cleared | cleared |

A probe moves only what probes wrote. `publish_relative_offset` moves all children of a box, also those that an earlier column placed and that no later layout places again: with `overflow: hidden; position: relative; top: 5px` on a box that breaks between two children, the second column's probe reaches the first child. If a probe's move took the placed bit, that child would lose its box (cell CONT). That the definitive layouts of the columns each move it is `#11-relative-offset-applied-once-per-column`.

A definitive move does not place: a node that only a probe laid out is not published because its parent moved. Definitive, probe, definitive on one node is normal (a break taken earlier lays a child out again in the next column) and ends with demoted cleared. `sweep_output` counts demoted from the stamps, so a placed value that a probe removed is counted too.

Who passes what: `clear_inline_flows` and `drop_unplaced` gain a parameter (`env.is_probe`, the table's `input.is_probe`); the `InColumn` removals are definitive, as they are gated today; the `ColumnFlowSlice` removals pass `is_probe` of the input or environment they run in, in `fill_columns_sequential` that of `col_input` and not its parameter `probe`, which is false below an ancestor's probe.

### §1.1 Every component that layout writes on a node

Counts: `git grep -n -w set_layout_box -- crates/layout ':!*/tests/*' ':!*tests.rs' | grep -c 'dom\.set_layout_box('` gives 14 (80e547fc8 said 15). Three of the writers have no probe status in scope today: `empty_container_box`, `assign_inline_layout_boxes`, `set_box` of `RowTracks`.

| Component | Written at | Removed today | Read or moved in a pass | How the rule holds |
|---|---|---|---|---|
| `LayoutBox` | 14 calls: block `block/mod.rs`, `block/children/helpers.rs`, `lib.rs`, `positioned/layout.rs`, `inline/pack/boxes.rs`; flex and grid `lib.rs`; multicol `lib.rs`; table `lib.rs` (3), `helpers.rs`, `tracks.rs`; `layout/mod.rs` (relative offset) | `drop_unplaced` only | §1.2 | stamp and sweep |
| `InlineClientRects` | `assign_inline_layout_boxes` | same function, when the element has one line | `shift_descendants_inner` | stamp and sweep |
| `InlineFlow` | `reconcile_flows`, `commit_columns`; never by a probe | `clear_inline_flows`, called by inline layout only | `shift_descendants_inner`; `commit_columns`, which writes the column on a whole run | stamp and sweep (L-E) |
| `ColumnFlowSlice` | `reconcile_flows`, `stack_block_children`; never by a probe | taken by `fill_columns_sequential` and `flush_inline_run`; removed in `layout_inline_context_fragmented`, `reconcile_flows`, `layout_multicol` | the same takers; `layout_inline_context_fragmented`; `shift_descendants_inner` moves its lines | stamp: an old carrier is not taken. Sweep: an old one goes; one of this pass may stay, nothing reads it after the pass |
| `InColumn` | `commit_columns`, on the children of a broken block container but not on a text, and on the atomics and inline boxes of a broken run; never by a probe | `layout_inline_context_fragmented` | none in a pass; `column_of` after it | sweep |
| `MulticolInfo` | `layout_multicol`, also as a probe | nowhere | none in a pass; paint after it | stamp and sweep (L-F) |
| `ScreenViewport`, `ScreenContentExtent` | `layout_tree`, on the Document | overwritten by every pass | none | every pass writes them; not swept |
| `InlineText` | `rendered_text.rs`, by a read after the pass | never | none | carries the published generation and is compared with it; not pass output |
| `CheckedPrefix` | `prepare_checked_prefix` (`dom/tree/membership.rs`), called by `layout_tree` | by its own revision | tree membership | not pass output: keyed by the tree's revision |
| `AnonymousTableMarker`, wrapper nodes | table `fixup.rs` | with the wrapper | table layout | nodes that layout makes; not covered (§7) |
| `LayoutStamp` (NEW) | the operations of §1.0 | `sweep_output` | — | the mark itself |
| fragments (`FragmentTree`, not on nodes) | `commit_columns`; never by a probe | cleared when a pass begins; `remove_made_by` | `shift_descendants_inner`, `snapshot` readers | cleared per pass; no sweep of the index is needed |
| `ComputedStyle` | `blockify_item_styles`, `restore_descendant_styles`, table fixup | — | — | not output: an input that layout rewrites. Receivers: the writer-removal PR of [the probe plan §9.4](2026-12-layout-reuse-within-pass.md) and BX-4 |

**A type added later.** Test `layout_output_census` (elidex-layout) lays out one page that uses every formatter, a multicol with a break, an atomic and a rule, and positioned and relative boxes. It compares the component types of each node before and after `layout_tree`. A type that the pass added must be in `layout_output_types` or a named exception with its reason (the two Document components, `AnonymousTableMarker`). A new component without an `impl` line is red there. Wire #5 sees a raw write that names a listed type; it does not see one through a binding (`#11-layoutbox-field-typed-reader-coverage` owns that gap). The two such writes of today (`MulticolInfo` in multicol `lib.rs`, `ColumnFlowSlice` in `stack.rs`) move to `put_output`. A raw write that is missed has no stamp: layout does not read it and the sweep removes it, so output is lost and a cell sees it; old output does not come back.

### §1.2 Readers

**Inside a pass; all go to `output`, `output_mut` or `take_output`** (they were raw reads on main). No raw access to the six types is left in production code under `crates/layout` but for the two files named below; wire #5 checks it.

| Reader | File | Was the value written before it in the same pass? |
|---|---|---|
| atomic's baseline, `pack` of `LinePacker` | `inline/pack/mod.rs` | yes |
| `read_item_baselines` | flex `baseline.rs` | **no** for an item that nothing has measured: §1.4 |
| first item's baseline in `layout_flex` | flex `lib.rs` | yes |
| `snapshot` | multicol `fill.rs` | yes |
| `reposition_atomic_box` | `inline/mod.rs` | yes |
| the page stamp in `dispatch_inner` | `layout/mod.rs` | yes |
| `content_extent` | `layout/mod.rs` | **no: L-A** |
| `shift_descendants_inner` (box, line rectangles, flow, waiting lines) | `block/children/shift.rs` | **no: L-B, L-E** |
| `begun` in `assign_inline_layout_boxes` | `inline/pack/boxes.rs` | **no: L-C**, no reaching path shown. It asks "written", as a probe of a broken inline needs; a column that takes a part of an element without a rectangle would leave a probe's box, and no input that does this was found |
| `find_tallest_monolithic` | multicol `fill.rs` | **no: L-D** |
| the `InlineFlow` of a whole run, `commit_columns` | multicol `lib.rs` | yes |
| carrier: `flush_inline_run`, `fill_columns_sequential`, `layout_inline_context_fragmented` | `block/children/helpers.rs`, `fill.rs`, `inline/mod.rs` | yes in the cases read; no path to an old carrier shown |

**After the pass; they stay as they are and the sweep serves them.** In `crates/layout`: `hit_test.rs` (box) and `positioned/column.rs` (`InColumn`), both called by paint and hit testing. Outside: elidex-render (for a screen page; for a printed page §0.5 serves them, through `builder/paged.rs`) `builder/walk.rs`, `builder/paint/mod.rs` (box, `MulticolInfo`), `builder/inline.rs`, `builder/inline_flow.rs` (`InlineFlow`); elidex-a11y `tree.rs`; elidex-dom-api `element/layout_query.rs` (box, `InlineClientRects`); elidex-js `vm/host/resize_observer.rs`, `intersection_observer.rs`; elidex-shell `content/event_handlers.rs`, `content/iframe/lifecycle.rs`, `content/scroll.rs` (the scroll target; the extent is no longer computed there), and the readers of `screen_content_extent`. Their move to `screen_geometry()` is C-4 of the geometry seam, not this PR's.

### §1.3 C1 to C4 on today's main

| | Applies to | State on main | This PR |
|---|---|---|---|
| C1 | `assign_inline_layout_boxes`, `inline/pack/boxes.rs` | boxes are written anew in every pass and one line removes the rectangles: done | what is left of the slot: an element that inline layout no longer reaches, or reaches without content, keeps box and rectangles. The sweep removes them (cells N1, N2); closes `#11-inline-relayout-box-staleness` |
| C2 | the same function; its caller `layout_inline_context_fragmented`, `inline/mod.rs` | the skip key is `atomics`, the map that `atomic::layout_atomic_items` of that call returned: done | unchanged, never the stamp. The `begun` arm asks `output` and so skips in fewer cases than main, never in more. The function gains `Placement` |
| C3 | the readers after the pass, §1.2 | read the raw box | cells R1 to R4, or the reason in §4 (`scrollIntoView`) |
| F2 (PM 1915) | `assign_inline_layout_boxes` | an element with `display: contents` inside an inline gets a box in every pass, so no sweep takes it | it gets no box and no line rectangles. CSS Display 3 §2.5 replaces the element by its contents, so its text is recorded for the nearest ancestor in the run that has a box, where a new page without the element records it. Only the owner of the bounds changes: style, font and the element of the `InlineFlow` run stay the `contents` element's; otherwise the text would count for no scroll extent. `position` on it is `#11-inline-contents-element-treated-as-box` (cell A3) |
| C4 | `layout_pages_with_tokens`, `layout/mod.rs`; `screen_layout_pass` | print writes with the screen's number | §0.5; cell K4 |

### §1.4 Two readers that get their value first (Layout agrees, 12-25)

- **Baseline of a flex item.** `layout_items_cross` skips an item with a definite cross size, and `collect_flex_items` measures no item with a definite main size and no automatic minimum. `read_item_baselines` then reads the box of the pass before: main is wrong in the first frame and right from the second. The item is no longer skipped if its baseline is used: horizontal container, `align` baseline, no auto cross margin. One predicate, `aligns_by_baseline`, says this, here, in `read_item_baselines`, `line_metrics` and `cross_align_offset`. `final_cross` stays the definite size. Pinned layout counts may change only on pages with such an item; anything else stops the work and goes to Layout. Cost: one more probe per nesting level; the count of a page with six nested baseline containers is recorded.
- **Bottom caption of a table that breaks in a multicol.** `layout_table` lays it out only without a break token and not in a continuation, so never in a broken table; only the probe of the unbroken height does, and main paints that box. The condition "not a continuation" goes: the last fragment places it, in a multicol and on a printed page. A caption that does not fit in the rest of the column is `#11-resumed-flex-grid-table-one-row-per-fragment`'s.

## §2. Coupled invariants

- **I-made**: after a screen pass, node output is exactly what a definitive placement of that pass wrote.
- **I-read**: inside a pass, `output` returns only values written in this pass.
- **I-probe**: a probe may write boxes, line rectangles and `MulticolInfo` as scratch; none of it is published.
- **I-phase**: a paged run starts without output of earlier passes; its own output is never swept, and is old for the next screen pass.
- **I-same**: a second pass over unchanged inputs changes no output and removes nothing of an earlier pass (`stale == 0`). `scratch` may be above 0 and is equal in both.

| Pair | Where they meet | What holds | Cell |
|---|---|---|---|
| I-made × I-read | a box that this pass does not make is read before the sweep | the reader gets none; the sweep alone would repair it one pass late | D1 |
| I-made × I-probe | a node that only a probe reached; a placed box that a probe wrote over | no placed bit, so swept | K1, K3, K5 |
| I-made × I-phase | a box that only print made | the next screen pass does not write it, so it goes | K4 |
| I-made × I-same | relative parent, old child output | nothing old is moved; nothing is left to move in the next pass | A2, E1 |
| I-read × I-probe | a probe reads what it wrote; C2's second definitive measurement | `written` is set by any write; the inline skip key is not the stamp | D1 control, N3 |
| I-read × I-phase | print reads a box of the screen pass | print has its own pass number, and nothing old is there | K4 |
| I-read × I-same | a continued inline fragment asks for the box of the fragment before | it is of this pass or absent (L-C) | N3 |
| I-probe × I-phase | a probe inside print | the same bits as on screen; print is not swept, so they are not read | K5; K4's page runs probes |
| I-probe × I-same | the same probes run in both passes | equal stamps and values | S1 |
| I-phase × I-same | screen, print, screen | the second screen pass equals a new page | K4 |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Display 3 §2.5 Box Generation: the none and contents keywords | `none` | the element and its descendants generate no boxes: shown, hidden, shown again | `EcsDom::sweep_output` (NEW) | ✓ | yes |
| CSS Display 3 §2.5 Box Generation: the none and contents keywords | `contents` | the element generates no box; its children do | `EcsDom::sweep_output` (NEW), `content_extent` | ✓ | yes |
| CSSOM View 1 §2 Terminology | scrolling area | the boxes of the viewport's descendants: a box of this pass; no box | `content_extent` | partial: border edges, not margin edges | yes |
| CSSOM View 1 §6 Extensions to the Element Interface | `getClientRects()` steps 1 and 3 | no associated box; one rectangle per box fragment | the input of `GetClientRects`; its code is unchanged | partial: step 1's empty list is `#11-getclientrects-without-box` | no: not exposed to script yet |
| WHATWG HTML §15.1 Introduction | being rendered | has a CSS layout box; has none | `collect` of `ScreenGeometry` | ✓ | yes |
| CSS Positioned Layout 3 §3.3 Relative Positioning | inset moves the box | a box of this pass; old output of a node without a box | `shift_descendants_inner` | ✓ | yes |
| CSS Multi-column Layout 1 §7.1 Column Balancing: the column-fill property | `balance` | the height comes from this pass's content | `find_tallest_monolithic` | ✓ | yes |
| CSS Multi-column Layout 1 §2 The Multi-Column Model | multi-column container | is one; is one no longer | `EcsDom::sweep_output` (NEW) | ✓ | yes |
| CSS Flexible Box Layout 1 §4 Flex Items | child text sequence | text of a block that became a flex container | `EcsDom::sweep_output` (NEW) | partial: the anonymous flex item for the text is `#11-direct-text-in-flex-and-grid-not-an-item` | yes |
| Resize Observer 1 §3.4.8 Calculate box size, given target and observed box | step 3 (with §3.3.1) | target has a box; has none | none; input only | ✓ | yes |
| Intersection Observer §3.2.10 Run the Update Intersection Observations Steps | steps 2.2.7, 2.2.11 | bounding box of a target with a box; without | none; input only | partial: what a target without a box counts as is the observer crate's rule, not pinned here | yes |
| WHATWG HTML §2.5.7 Lazy loading attributes | resume when intersecting | pending frame with a box; without | none; input only | partial: the same | yes |
| CSS Flexible Box Layout 1 §9.4 Cross Size Determination | step 1 | an item is laid out for its cross size; its baseline comes from that layout | the shared predicate (NEW) in `layout_items_cross` | partial: as on main, items whose inline axis is not parallel to the main axis are aligned too (step 2.1 leaves them out) | yes |
| CSS Tables 3 §3.11 Positioning of cells, captions and other internal table boxes | position of a caption | bottom caption of a broken table | `layout_table` | partial: see §1.4 | yes |

**Breadth**: K=8, M=11. **Split decision**: one PR (PM 3451). The rows are consequences of one lifetime rule; a split would land a sweep whose readers still read old output in the pass, or a reading function with nothing that removes.

### §3.1 User-input touch audit

Every row is reached by a script that changes `display`, `columns` or text, or removes a node. No new input is parsed. Adjacent existing code: `GetClientRects` makes a zero rectangle for an element without a box (`#11-getclientrects-without-box`); flex and grid do not lay out a child text sequence (`#11-direct-text-in-flex-and-grid-not-an-item`). Neither is changed and no cell pins either value.

## §4. Cells

Tests first: each is written and run on main before the fix. One that is not red is dropped and reported, unless marked control. "New page" means: build a page from the final state as markup, run one frame, and compare the display list text, `ScreenContentExtent` and the boxes from `screen_geometry()`. "Again" means a further frame without a change gives equal output and, from commit 3 on, `stale == 0`. No cell states a value that a spec does not give or that main has wrong: it compares with a page that had the final state from the start.

| Cell | Input | Expected | On main (by reading) | Mutants killed |
|---|---|---|---|---|
| B1 | `c_roots_removed_geometry` in `bx1.rs`, un-ignored; `leaves_the_page` asserts no box | removed element: no `LayoutBox`, no fragment, extent of the control | red (ignored) | no sweep; sweep of connected nodes only |
| B2 | loaded `srcdoc` iframe; its parent `display: none` for two frames, then shown | none of the six components on the parent's subtree while hidden; `principal_fragment(iframe)` some, none, none, some; new page | red for the components; the seam part is a control (none since #1120) | no sweep; sweep of boxes only |
| A1 (L-A) | `<div style="height:5000px">` becomes `display: contents` | new page | red: extent keeps 5000 | extent read before the sweep |
| A2 (L-B, S3) | A1 inside `position: relative; top: 10px` | new page; again | red: extent grows 10px per frame | no sweep |
| A3 (F2) | `display: contents` on a span: a direct child of a block, and nested in a span with text around | no `LayoutBox`, no line rectangles, in every frame, with the style there from the start; box of the outer span, scroll extent and painted text equal the page with the text directly in the outer span; with `color` on the `contents` element alone, its text has that color | nested: red; direct: control | condition removed; text recorded for no element |
| CONT | `columns:2; column-fill:auto; height:100px` around a box with `overflow:hidden; position:relative; top:5px` and two children of 60px; the same with a span over lines instead of the first child | the first child (the span) has a box and its line rectangles after the sweep; demoted 0; the first child is moved by 10px, once by each column's definitive layout and by no probe (5px is right: `#11-relative-offset-applied-once-per-column`) | red for the position (15px by reading); the box is a control | a probe's move takes the placed bit |
| SL | a child of a shadow host that loses its slot; a subtree that leaves the flat tree (`attachShadow` on its parent, no slot); children in normal flow | new page; none of the six components on them | red | sweep keyed on the flat tree or on connection |
| D1 (L-D) | `<div style="columns:2"><span style="overflow:hidden">lines</span><p>…</p></div>`, span emptied | column height of a new page. Control: a block with `overflow: hidden` and a fixed height, taller than the balanced text, is the column height | red: old height is the lower bound | raw read in `find_tallest_monolithic` |
| E1 (L-E, S4) | relative parent; `<div id=d>text</div>` becomes `display: flex` | new page; again | red: old text painted, 10px further per frame | sweep without `InlineFlow` |
| F1 (L-F) | `columns: 2` with a column rule becomes `columns: auto` | new page: no rule | red | sweep without `MulticolInfo` |
| N1 | a span over three lines becomes `display: none` (PM 2119) | no `InlineClientRects`, no box; shown again: new page | red | sweep without line rectangles |
| N2 | the same span, emptied | box and line rectangles of a new page | red | sweep keyed on "has a stamp" |
| N3 | control: an inline moved between frames; three lines to one; inline to atomic; two definitive fills of a balanced multicol with a broken inline | new coordinates and a box in an unchanged third frame; no old line list; new page | green | inline skip keyed on the stamp; sweep removes placed output |
| K1 | unit: `put_output` as probe only | swept | new function | placed bit set by a probe |
| K3 | unit: definitive, then probe by write and by removal: demoted counted, read before the assertion; by move: value and bits unchanged. The assertion holds on every page above, on the census page, and on a float with an orthogonal child in a multicol | as said | new function | probe keeps the placed bit |
| K5 | unit: §1.0's table, each operation with each `Placement` on: nothing, a probe's value, a placed value, a probe's value over a placed one, a placed value that a probe removed, a value of an earlier pass (`output`, `output_mut`, `take_output` give none) | the table | new function | any cell of the table changed; `output_mut` or `take_output` returns old values |
| K6 | content past `MAX_OVERFLOW_COLUMNS` | no box; `scratch` equal in two frames, `stale == 0` | red: painted at the measured place | one count for both kinds |
| BL | horizontal flex, `align-items: baseline`, two items, one `width:100px; min-width:0; height:50px` with text | first frame and second equal; the text baselines of both items are equal | red: the first frame differs | item skipped |
| CAP | a table with a bottom caption that breaks between rows in a multicol, `column-fill: auto` and `balance`; a table over two printed pages | caption below the last row in the last column; again | red | condition kept |
| K4 (C4) | screen, print, screen in one World; the page has a flex item with text, so probes run in print; one element in print only, one on screen only; `columns` with a rule on screen only; a block on screen that is `display: contents` in print | the printed pages equal those of a World that had no screen frame; `screen_geometry()` is none after print; then the screen frame equals a new page | red: the rule is printed, the subtree is lost | print without `begin_layout_pass` or without its removal |
| R1 | `ResizeObserver` on a sized box; ancestor hidden two frames, shown | one record 0×0, then one with the size | red (predicted from the raw read only) | no sweep |
| R2 | `IntersectionObserver`, threshold 0.5, same steps | the record after hiding equals the first record of a page whose target was hidden from the start; then as when shown there | red (predicted) | no sweep |
| R3 | pending lazy iframe moved into the viewport while its parent is hidden | loads in the same frame as on a page whose parent was hidden from the start | red (predicted) | no sweep |
| R4 | `getBoundingClientRect` of an element in a subtree that was hidden | the answer of a page on which it was hidden from the start (the handler is called directly: page scripts cannot reach it yet) | red | no sweep |
| S1 | census page and every page above | again | green for unchanged pages | stamp not renewed; counts not zero |
| C1 | `layout_output_census` (§1.1) | no unlisted type | new test | a raw insert of an unlisted type |

No cell for: `scrollIntoView` on a hidden element (its handler lacks step 7 of the algorithm and page scripts cannot call it: `#11-scroll-into-view-viewport-effect-lost`); absolutely positioned children of a shadow host without a slot (this pass makes their box: `#11-layout-physical-children-in-shadow-hosts`); L-C (no path shown; it moves to `output`); the carrier (the same); accessibility bounds (a `display: none` subtree is not in the tree that holds bounds; if the implementer finds a node that keeps old bounds it becomes a cell); paint's root choice and hit testing (covered by the display lists of B1 and by `leaves_the_page`).

If the assertion fails on any page, a definitive layout ends on a probe: stop and report to Layout and the PM. The stamp is not weakened to hide it.

## §5. Commits, files, checks

1. **Tests**: the cells that need no new function (all but K1, K3, K5, C1 and the counts), in `crates/shell/elidex-shell/src/pass_output_tests.rs` (NEW), as all of them build pages; red ones recorded with their output on main.
2. **The two readers of §1.4, and F2.** Green: BL, CAP, A3.
3. **The one place that removes**: `layout_output.rs` with the stamp, `put_output`, `output_mut`, `take_output`, `begin_layout_pass`, `sweep_output`; all writers, movers and removers moved; the three old functions and the seam's filter deleted; the paged entry; K1, K3, K5, C1 and the counts added. Green: B1, B2, A1, A2, SL, E1, F1, N1, N2, K1, K3 to K6, R1 to R4, C1.
4. **The reading function**: the plain reads of §1.2 moved to `output`; wire #5 for the six types, complete from here. Green: D1. L-B, L-C and L-E have no page cell of their own: after commit 3 the old output is gone at the end of the same pass. K5 holds the functions.
5. **Rows**: the comments that describe old boxes as kept (`unrendered_document_tests.rs`, `layout_records.rs`, `fragment_tree.rs`), the speed table of §6. BX-2 §7.7 is rewritten to agree: the mark is `LayoutStamp`; it does not go when the two sets are equal, because reads inside a pass need it; the sweep takes all output types; it runs in `screen_layout_pass` after layout and before the publish; print output is old by its pass number. Also the row of the probe plan §5.5, the row of this slot in the umbrella `2026-12-render-constructs-out-of-dom-tree.md` §8 and the function names in `docs/audits/2026-07-layoutbox-reader-inventory.md`.

**No file over 1000 lines is touched, so no split comes first.** Largest touched: `dom/mod.rs` 957, table `lib.rs` 940, `fragment_tree.rs` 915 (comments), block `lib.rs` 888, `inline/pack/mod.rs` 830, grid `position.rs` 794, `block/mod.rs` 706, `layout/mod.rs` 692, `positioned/layout.rs` 675, `stack.rs` 668, multicol `lib.rs` 666, grid `lib.rs` 657, `inline/mod.rs` 644, flex `lib.rs` 590, `geometry.rs` 564 (shrinks), `fill.rs` 555, `reconcile.rs` 431, `shift.rs` 237. `hit_test.rs` is 1000 and is not touched. Removing B1's ignore needs no change in the render-constructs ratchet's scripts (it reads the ignores that are there). Branch `layout-clip-of-further-boxes` edits `positioned/layout.rs`, and the frame-reuse branch adds to `dom/mod.rs`.

**With #1336 (broken boxes at every depth) and #1324 (item alignment), which landed first**: `commit_columns`, `snapshot` and the shifter have the form of #1336, and the line metrics of a flex line that of #1324. Every access of theirs to one of the six types goes through `put_output`, `output`, `output_mut` or `take_output`. `commit_columns` runs in definitive passes only, so it writes as `Definitive`; `snapshot` takes the lines with the placement of the column's input. #1324 probes an item with a stated cross size for its baseline as this PR does: one probe and one predicate are left.

Checks (the assertion of §0.4 is active in all of them): tests of elidex-ecs, the six layout crates, elidex-render, elidex-dom-api, elidex-a11y, elidex-js and elidex-shell with all features; both clippy tasks; `mise run trip-wires`; `mise run doc`.

## §6. Speed

A write costs one more read of the stamp and no more archetype moves than main, which already inserts box and generation as one bundle. A read costs one more lookup. The sweep is one pass over the holders of each type, with no structural change on an unchanged tree.

Release build, `layout_tree` only, on 1,000 and 10,000 element trees (block, inline text, one flex and one table per 100), with the small in-memory font: 15 alternating pairs against main and an A/A run.

- A sample is one pass; in the `display: none` case it is one round, a pass with the half hidden and one with it shown. The two passes of a round take different times, so a median over single passes would jump between them.
- The result is the ratio of the medians of the samples. Limit 1.05. The ratio of all totals may be reported and decides nothing: one outlier moves it.
- The A/A run uses the same statistic. If it is off by more than 1.05, time decides nothing: the retired instructions of the hidden and of the shown passes are compared apart, and each ratio is at most 1.02.
- Over the limit: stop and report to the PM and Layout; the shape is not changed for it.

| Tree | Case | Main | PR | Ratio | A/A | Limit | Instructions (if A/A is off) |
|---|---|---|---|---|---|---|---|
| 1k | unchanged frames | 86.2 ms | 84.7 ms | 0.983 | 0.937 | 1.05 | 0.997 |
| 1k | half the tree alternates `display: none` | 58.7 ms | 58.8 ms | 1.001 | 1.001 | 1.05 | |
| 10k | unchanged frames | 403.1 ms | 400.7 ms | 0.994 | 1.026 | 1.05 | |
| 10k | half the tree alternates `display: none` | 590.7 ms | 594.0 ms | 1.006 | 1.004 | 1.05 | |

Apple M4, rustc 1.99.1, 15 pairs a row, 2026-12-25. The two rows of unchanged frames are from a first run at a load average of 10 to 75. That run had no valid rows for `display: none` (1k: 1.053 with an A/A of 1.030; 10k: 10 of 15 pairs), so these were measured once more at a load of 4 to 9.

Counts per pass: on the 1k tree 1,472 entries visited, on the 10k tree 14,702; stale 0 on unchanged frames, 735 and 7,350 in the pass that hides half the tree; scratch 0 and demoted 0 everywhere.

## §7. What the next plan may rely on

For the frame-reuse plan (`2026-12-frame-reuses-published-pass.md`; its I1 and cells S3, S4): a pass reads no output of an earlier pass, for the six types of §1.1 and for fragments; a second pass over the same inputs gives the result of the first (S1). Not covered here and named there: nodes that layout makes (table wrappers), and the `ComputedStyle` writes of §1.1's last row.
