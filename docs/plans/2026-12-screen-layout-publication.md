# A layout pass leaves only what it made, and reads only what it made

L3 writes, Owner Layout · closes `#11-layout-box-retained-after-display-none` and `#11-inline-relayout-box-staleness` · one PR (PM 3451) · code read at main 8db5b1ccc · Layout's conditions C1 to C4 (PM 1909) are binding · [BX-2 §7.7](2026-12-render-constructs-bx2-box-relation.md) inherits the sweep with its mark · [P2-D §4](2026-12-shadow-slot-downstream-integration.md) owns the later CSSOM change for an iframe's document.

Changed against 80e547fc8: the rule now covers every component that layout writes on a node, not boxes alone; the mark is the pass number that main already has (#1120), extended, and no second marker; six defects found by reading (L-A to L-F) are acceptance rows.

## §0. Decisions

1. **The rule.** At the end of a screen pass a node holds only layout output that a definitive placement of this pass wrote. Inside a pass, layout reads and moves only output written in this pass. A pass over unchanged inputs gives the result of the pass before.
2. **One mark, two facts.** `ScreenGeneration` alone is not enough. A reader in the middle of a pass needs "written in this pass, by a probe or not", because a probe reads its own scratch boxes. The sweep needs "the value that is there was written by a definitive placement", because a box that only a probe wrote must not be published. One component per node, `LayoutStamp` (NEW), carries the pass number and both facts as two bit sets with one bit per output type. It replaces `ScreenGeneration`. There is no mark per component type and no separate insert or removal of a mark.
3. **One mechanism for all six output types** (§1.1). The pass number is the logical clear of all node output, as `clear` of `FragmentTree` is for fragments. The sweep makes that clear physical for the readers that run after the pass.
4. **A probe that writes over a placed value takes the placed bit away.** The value is scratch now. A later definitive placement sets the bit again. So scratch is never published; a layout that ends on a probe loses the box and a test sees it (cell K3), where main publishes the probe's position. `sweep_output` holds `debug_assert_eq!(demoted, 0)`, so every test that lays out a page (layout, render, shell, the WPT runs) checks that no layout ends on a probe, not the pages of §4 alone.
5. **Paged layout starts a pass of its own and is never swept** (C4). `layout_pages_with_tokens` calls `begin_layout_pass` (NEW) where it clears the fragments today. So print does not read screen output in the middle of its pass, and the next screen pass sees print output as old: nothing has to clear marks at screen entry.
6. **The filter in `collect` of `ScreenGeometry` goes.** After the sweep an old box does not exist, so the seam needs no second rule. `screen_geometry()` stays the seam for readers outside layout.
7. **Removals inside a pass stay** (`clear_inline_flows`, the `InColumn` and `ColumnFlowSlice` removals, `drop_unplaced`, the one-line case in `assign_inline_layout_boxes`). They replace output between two measurements of one pass. The sweep is the one place that removes what a pass did not make.

Principles: the facts are a counter, a component and one query at the end of the phase (ECS-native first); one writer, one reader and one remover for six types (One issue, one way); no reader repairs old output by a filter of its own (no reactive fix).

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/core/elidex-ecs/src/dom/layout_output.rs` (NEW) | `LayoutOutput` (NEW) | trait with one bit per type; its six `impl` lines are the list of §1.1 |
| same | `LayoutStamp` (NEW), private | `{ pass: u64, written, placed, demoted }`; the three sets are one byte each |
| same | `Placement { Probe, Definitive }` (NEW) | what a writer says about its write |
| same | `EcsDom::begin_layout_pass` (NEW) | advances the pass number and clears the fragments; the only place that does either |
| same | `EcsDom::put_output` (NEW) | writes value and stamp as one bundle; replaces `set_layout_box` and the raw inserts of the other five types |
| same | `EcsDom::output`, `output_mut`, `take_output` (NEW) | the reading function: `Some` only if the stamp says "written in this pass"; `output_mut` replaces `layout_box_mut`; `take_output` removes the component in any case, replaces `remove_layout_box` and the raw removals |
| same | `EcsDom::sweep_output` (NEW), `SweepCounts` (NEW), `EcsDom::last_sweep` (NEW) | for each of the six types one query: remove the component where the stamp is of an earlier pass, is missing, or lacks the placed bit; then remove stamps of earlier passes. Counts: visited, removed, demoted |
| `dom/geometry.rs` | `screen_layout_pass` | `begin_layout_pass`, the closure, `sweep_output`, publish. `set_layout_box`, `layout_box_mut`, `remove_layout_box`, `ScreenGeneration` and the filter in `collect` are deleted |
| `dom/mod.rs` | field `screen_generation` | renamed `layout_pass`; `published_screen_generation` keeps its name and meaning |
| `elidex-layout-block/src/lib.rs` | `LayoutInput::placement`, `LayoutEnv::placement` (NEW) | `is_probe` as a `Placement`; `empty_container_box` gains the parameter |
| `elidex-layout/src/layout/mod.rs` | `layout_tree`, `content_extent`, `layout_pages_with_tokens` | the extent is computed after the bracket returns, from swept output; paged entry per §0.5 |
| `.claude/tools/layout-box-reader-trip-wire.sh` and its allowlist | wire #5 | names the six types and the new file as the write path; one control sample per type; allowlist regenerated |

All output writes, by any type, invalidate the phase as box writes do today. The sweep is in `screen_layout_pass`, after the closure and before the publish, so no publisher can leave it out. This is one step later than "the end of the closure" in Layout's review; the place is still the one entry, and what counts as placed is still said by layout at each write. Layout confirms in its review of this memo.

### §1.1 Every component that layout writes on a node

Counts: `git grep -n -w set_layout_box -- crates/layout ':!*/tests/*' ':!*tests.rs' | grep -c 'dom\.set_layout_box('` gives 14 (80e547fc8 said 15). Three of the writers have no probe status in scope today: `empty_container_box`, `assign_inline_layout_boxes`, `set_box` of `RowTracks`.

| Component | Written at | Removed today | Read or moved in a pass | How the rule holds |
|---|---|---|---|---|
| `LayoutBox` | 14 calls: block `block/mod.rs`, `block/children/helpers.rs`, `lib.rs`, `positioned/layout.rs`, `inline/pack/boxes.rs`; flex and grid `lib.rs`; multicol `lib.rs`; table `lib.rs` (3), `helpers.rs`, `tracks.rs`; `layout/mod.rs` (relative offset) | `drop_unplaced` only | §1.2 | stamp and sweep |
| `InlineClientRects` | `assign_inline_layout_boxes` | same function, when the element has one line | `shift_descendants_inner`, `commit_columns` | stamp and sweep |
| `InlineFlow` | `reconcile_flows`, `commit_columns`; never by a probe | `clear_inline_flows`, called by inline layout only | `shift_descendants_inner`; the assertion in `commit_columns` | stamp and sweep (L-E) |
| `ColumnFlowSlice` | `reconcile_flows`, `stack_block_children`; never by a probe | taken by `fill_columns_sequential` and `flush_inline_run`; removed in `layout_inline_context_fragmented`, `reconcile_flows`, `layout_multicol` | the same takers; `layout_inline_context_fragmented` | stamp: an old carrier is not taken. Sweep: an old one goes; one of this pass may stay, nothing reads it after the pass |
| `InColumn` | `commit_columns`; never by a probe | `layout_inline_context_fragmented`, `commit_columns` | none in a pass; `column_of` after it | sweep |
| `MulticolInfo` | `layout_multicol`, also as a probe | nowhere | none in a pass; paint after it | stamp and sweep (L-F) |
| `ScreenViewport`, `ScreenContentExtent` | `layout_tree`, on the Document | overwritten by every pass | none | every pass writes them; not swept |
| `InlineText` | `rendered_text.rs`, by a read after the pass | never | none | carries the published generation and is compared with it; not pass output |
| fragments (`FragmentTree`, not on nodes) | `commit_columns`; never by a probe | cleared when a pass begins; `remove_made_by` | `shift_descendants_inner`, `snapshot` readers | cleared per pass; no sweep of the index is needed |
| `ComputedStyle` | `blockify_item_styles`, `restore_descendant_styles`, table fixup | — | — | not output: an input that layout rewrites. Receivers: the writer-removal PR of [the probe plan §9.4](2026-12-layout-reuse-within-pass.md) and BX-4 |

**A type added later.** Test `layout_output_census` (elidex-layout) lays out one page that uses every formatter, a multicol with a break, an atomic and a rule, and positioned and relative boxes. It compares the component types of each node before and after `layout_tree`. A type that the pass added must be one of `LayoutOutput`'s or a named exception with its reason (the two Document components). A new component without an `impl` line is red there, and a raw write of a listed type is red at wire #5.

### §1.2 Readers

**Inside a pass; all go to `output`, `output_mut` or `take_output`** (8 raw reads of `LayoutBox`, 3 `layout_box_mut`, 2 of `InlineClientRects`, 2 of `InlineFlow`, 3 of `ColumnFlowSlice`). No raw access to the six types is left in production code under `crates/layout` but for the two files named below; wire #5 checks it.

| Reader | File | Was the value written before it in the same pass? |
|---|---|---|
| atomic's baseline, `pack` of `LinePacker` | `inline/pack/mod.rs` | yes |
| `read_item_baselines`; first item's baseline in `layout_flex` | flex `baseline.rs`, `lib.rs` | yes |
| first item of row 0, `position_items` | grid `position.rs` | yes |
| `snapshot_box` | multicol `fill.rs` | yes |
| `reposition_atomic_box` | `inline/mod.rs` | yes |
| the page stamp in `dispatch_inner` | `layout/mod.rs` | yes |
| `content_extent` | `layout/mod.rs` | **no: L-A** |
| `shift_descendants_inner` (box, line rectangles, flow) | `block/children/shift.rs` | **no: L-B, L-E** |
| `begun` in `assign_inline_layout_boxes` | `inline/pack/boxes.rs` | **no: L-C**, no reaching path shown |
| `find_tallest_monolithic` | multicol `fill.rs` | **no: L-D** |
| line rectangles of a column; the `InlineFlow` assertion | multicol `lib.rs` | yes |
| carrier: `flush_inline_run`, `fill_columns_sequential`, `layout_inline_context_fragmented` | `block/children/helpers.rs`, `fill.rs`, `inline/mod.rs` | yes in the cases read; no path to an old carrier shown |

**After the pass; they stay as they are and the sweep serves them.** In `crates/layout`: `hit_test.rs` (box) and `positioned/column.rs` (`InColumn`), both called by paint and hit testing. Outside: elidex-render `builder/walk.rs`, `builder/paint/mod.rs` (box, `MulticolInfo`), `builder/inline.rs`, `builder/inline_flow.rs` (`InlineFlow`); elidex-a11y `tree.rs`; elidex-dom-api `element/layout_query.rs` (box, `InlineClientRects`); elidex-js `vm/host/resize_observer.rs`, `intersection_observer.rs`; elidex-shell `content/event_handlers.rs`, `content/iframe/lifecycle.rs`, `content/scroll.rs` (the scroll target; the extent is no longer computed there), and the readers of `screen_content_extent`. Their move to `screen_geometry()` is the reader audit's, not this PR's.

### §1.3 C1 to C4 on today's main

| | Applies to | State on main | This PR |
|---|---|---|---|
| C1 | `assign_inline_layout_boxes`, `inline/pack/boxes.rs` | boxes are written anew in every pass and one line removes the rectangles: done | what is left of the slot: an element that inline layout no longer reaches, or reaches without content, keeps box and rectangles. The sweep removes them (cells N1, N2); closes `#11-inline-relayout-box-staleness` |
| C2 | the same function; its caller `layout_inline_context_fragmented`, `inline/mod.rs` | the skip key is `atomics`, the map that `atomic::layout_atomic_items` of that call returned: done | unchanged, never the stamp. The `begun` arm asks `output` and so skips in fewer cases than main, never in more. The function gains `Placement` |
| C3 | the readers after the pass, §1.2 | read the raw box | cells R1 to R4, or the reason in §4 |
| C4 | `layout_pages_with_tokens`, `layout/mod.rs`; `screen_layout_pass` | print writes with the screen's number | §0.5; cell K4 |

## §2. Coupled invariants

- **I-made**: after a screen pass, node output is exactly what a definitive placement of that pass wrote.
- **I-read**: inside a pass, `output` returns only values written in this pass.
- **I-probe**: a probe may write boxes, line rectangles and `MulticolInfo` as scratch; none of it is published.
- **I-phase**: paged output is never swept, and is old for the next screen pass.
- **I-same**: a second pass over unchanged inputs changes no output and removes nothing.

| Pair | Where they meet | What holds | Cell |
|---|---|---|---|
| I-made × I-read | a box that this pass does not make is read before the sweep | the reader gets none; the sweep alone would repair it one pass late | D1 |
| I-made × I-probe | a node that only a probe reached; a placed box that a probe wrote over | no placed bit, so swept | K1, K2, K3 |
| I-made × I-phase | a box that only print made | the next screen pass does not write it, so it goes | K4 |
| I-made × I-same | relative parent, old child output | nothing old is moved; nothing is left to move in the next pass | A2, E1 |
| I-read × I-probe | a probe reads what it wrote; C2's second definitive measurement | `written` is set by any write; the inline skip key is not the stamp | D1 control, N3 |
| I-read × I-phase | print reads a box of the screen pass | print has its own pass number | K4 |
| I-read × I-same | a continued inline fragment asks for the box of the fragment before | it is of this pass or absent (L-C) | N3 |
| I-probe × I-phase | a probe inside print | writes without the placed bit; print is not swept, as today | K4 |
| I-probe × I-same | the same probes run in both passes | equal stamps and values | S1 |
| I-phase × I-same | screen, print, screen | the second screen pass equals a new page | K4 |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Display 3 §2.5 Box Generation: the none and contents keywords | `none` | the element and its descendants generate no boxes: shown, hidden, shown again | `EcsDom::sweep_output` (NEW) | ✓ | yes |
| CSS Display 3 §2.5 Box Generation: the none and contents keywords | `contents` | the element generates no box; its children do | `EcsDom::sweep_output` (NEW), `content_extent` | ✓ | yes |
| CSSOM View 1 §2 Terminology | scrolling area | the boxes of the viewport's descendants: a box of this pass; no box | `content_extent` | ✓ | yes |
| CSSOM View 1 §6 Extensions to the Element Interface | `getClientRects()` steps 1 and 3 | no associated box; one rectangle per box fragment | the input of `GetClientRects`; its code is unchanged | partial: step 1's empty list is `#11-getclientrects-without-box` | yes |
| WHATWG HTML §15.1 Introduction | being rendered | has a CSS layout box; has none | `collect` of `ScreenGeometry` | ✓ | yes |
| CSS Positioned Layout 3 §3.3 Relative Positioning | inset moves the box | a box of this pass; old output of a node without a box | `shift_descendants_inner` | ✓ | yes |
| CSS Multi-column Layout 1 §7.1 Column Balancing: the column-fill property | `balance` | the height comes from this pass's content | `find_tallest_monolithic` | ✓ | yes |
| CSS Multi-column Layout 1 §2 The Multi-Column Model | multi-column container | is one; is one no longer | `EcsDom::sweep_output` (NEW) | ✓ | yes |
| CSS Flexible Box Layout 1 §4 Flex Items | child text sequence | text of a block that became a flex container | `EcsDom::sweep_output` (NEW) | partial: the anonymous flex item for the text is not made (a defect on main, reported, not changed here) | yes |
| Resize Observer 1 §3.4.8 Calculate box size, given target and observed box | step 3 | target has a box; has none | none; input only | ✓ | yes |
| Intersection Observer §3.2.10 Run the Update Intersection Observations Steps | step 7 | bounding box of a target with a box; without | none; input only | ✓ | yes |

**Breadth**: K=8, M=11. **Split decision**: one PR (PM 3451). The rows are consequences of one lifetime rule; a split would land a sweep whose readers still read old output in the pass, or a reading function with nothing that removes.

### §3.1 User-input touch audit

Every row is reached by a script that changes `display`, `columns` or text, or removes a node. No new input is parsed. Adjacent existing code: `GetClientRects` makes a zero rectangle for an element without a box (`#11-getclientrects-without-box`); flex and grid do not lay out a child text sequence. Neither is changed and no cell pins either value.

## §4. Cells

Tests first: each is written and run on main before the fix. One that is not red is dropped and reported, unless marked control. "New page" means: build a page from the final state as markup, run one frame, and compare the display list text, `ScreenContentExtent` and the boxes from `screen_geometry()`. "Again" means a further frame without a change gives equal output and `last_sweep().removed == 0`.

| Cell | Input | Expected | On main (by reading) | Mutants killed |
|---|---|---|---|---|
| B1 | `c_roots_removed_geometry` in `bx1.rs`, un-ignored; `leaves_the_page` asserts no box | removed element: no `LayoutBox`, no fragment, extent of the control | red (ignored) | no sweep; sweep of connected nodes only |
| B2 | loaded `srcdoc` iframe; its parent `display: none` for two frames, then shown | none of the six components on the parent's subtree while hidden; `principal_fragment(iframe)` some, none, none, some; new page | red for the components; the seam part is a control (none since #1120) | sweep keyed on `written`; sweep of boxes only |
| A1 (L-A) | `<div style="height:5000px">` becomes `display: contents` | new page | red: extent keeps 5000 | extent read before the sweep |
| A2 (L-B, S3) | A1 inside `position: relative; top: 10px` | new page; again | red: extent grows 10px per frame | `output_mut` returns old boxes |
| D1 (L-D) | `<div style="columns:2"><span style="overflow:hidden">lines</span><p>…</p></div>`, span emptied | column height of a new page. Control: with the span's text kept the height is main's | red: old height is the lower bound | raw read in `find_tallest_monolithic`; `output` asks the placed bit |
| E1 (L-E, S4) | relative parent; `<div id=d>text</div>` becomes `display: flex` | new page; again | red: old text painted, 10px further per frame | sweep without `InlineFlow`; old flow moved |
| F1 (L-F) | `columns: 2` with a column rule becomes `columns: auto` | new page: no rule | red | sweep without `MulticolInfo` |
| N1 | a span over three lines becomes `display: none` (PM 2119) | no `InlineClientRects`, no box; shown again: new page | red | sweep without line rectangles |
| N2 | the same span, emptied | no box, no line rectangles | red | sweep keyed on "has a stamp" |
| N3 | control: an inline moved between frames; three lines to one; inline to atomic; two definitive fills of a balanced multicol with a broken inline | new coordinates and a box in an unchanged third frame; no old line list; new page | green | inline skip keyed on the stamp; sweep removes placed output |
| K1 | unit: `put_output` as probe only | swept | new function | placed bit set by a probe |
| K2 | unit: probe, then definitive | kept, definitive value | new function | — |
| K3 | unit: definitive, then probe: swept, `demoted == 1`. On the census page and on every page above: `demoted == 0` | as said | new function | probe keeps the placed bit |
| K4 (C4) | screen, print, screen in one World; one element shown in print only, one on screen only | after print: `screen_geometry()` is none, the print box exists, no sweep ran; after the screen frame: no output on the print-only element; new page | red: the print box stays | print without `begin_layout_pass`; sweep in the paged entry |
| R1 | `ResizeObserver` on a sized box; ancestor hidden two frames, shown | one record 0×0, then one with the size | red (predicted from the raw read only) | — |
| R2 | `IntersectionObserver`, threshold 0.5, same steps | one record not intersecting, ratio 0; then intersecting | red (predicted) | — |
| R3 | pending lazy iframe moved into the viewport while its parent is hidden | no load while hidden; one load when shown | red (predicted) | — |
| R4 | `scrollIntoView` on a hidden element | no scroll | red (predicted) | — |
| S1 | census page and every page above | again | green for unchanged pages | stamp not renewed; counts not zero |
| C1 | `layout_output_census` (§1.1) | no unlisted type | new test | an `impl` line removed |

No cell for: L-C (no path shown; it moves to `output`); the carrier (the same); accessibility bounds (a `display: none` subtree is not in the tree that holds bounds; if the implementer finds a node that keeps old bounds it becomes a cell); paint's root choice and hit testing (covered by the display lists of B1 and by `leaves_the_page`).

K3's unit cell reads the count before the assertion, through the function that counts. If the assertion fails on any page, a definitive layout ends on a probe: stop and report to Layout and the PM. The stamp is not weakened to hide it.

## §5. Commits, files, checks

1. **Tests**: the cells above, new files `crates/layout/elidex-layout/src/layout/tests/pass_output.rs` (NEW) and `crates/shell/elidex-shell/src/pass_output_tests.rs` (NEW); red ones recorded with their output on main.
2. **The one place that removes**: `layout_output.rs`, stamp, `put_output`, `begin_layout_pass`, `sweep_output`; all writers moved; the three old functions and the seam's filter deleted; wire #5. Green: B1, B2, A1, A2, E1, F1, N1, N2, K1 to K4, R1 to R4, C1.
3. **The reading function**: all readers of §1.2 moved. Green: D1. L-B, L-C and L-E have no cell of their own here: after commit 2 the old output is gone at the end of the same pass.
4. **Rows**: the comments that describe old boxes as kept (`unrendered_document_tests.rs`, `layout_records.rs`, `fragment_tree.rs`, the ignore reason in `bx1.rs`), the sentence on print marks in BX-2 §7.7, the speed table of §6.

**No file over 1000 lines is touched, so no split comes first.** Largest touched: `dom/mod.rs` 957, table `lib.rs` 940, `fragment_tree.rs` 915 (comments), block `lib.rs` 888, `inline/pack/mod.rs` 830, grid `position.rs` 794, `block/mod.rs` 706, `layout/mod.rs` 692, `positioned/layout.rs` 675, `stack.rs` 668, multicol `lib.rs` 666, grid `lib.rs` 657, `inline/mod.rs` 644, flex `lib.rs` 590, `geometry.rs` 564 (shrinks), `fill.rs` 555, `reconcile.rs` 431, `shift.rs` 237. `hit_test.rs` is 1000 and is not touched. Open: whether un-ignoring B1 needs a row change in the render-constructs ratchet (its two scripts are 1110 and 1099 lines).

**Layout's PR B** changes `shift.rs` and `fill.rs` in parallel; who lands second merges main. This PR's edits there are four accesses in `shift_descendants_inner` (box, line rectangles, and the two of the flow) and three in `fill.rs` (`snapshot_box`, the carrier, `find_tallest_monolithic`); no signature in either file changes. A merge keeps: every access to one of the six types in both files goes through `output`, `output_mut` or `take_output`, PR B's new `ColumnFlowSlice` branch in the shifter included; `base_column_position` is PR B's alone.

Checks (the assertion of §0.4 is active in all of them, and in the WPT subset that CI runs): tests of elidex-ecs, the six layout crates, elidex-render, elidex-dom-api, elidex-a11y, elidex-js and elidex-shell with all features; both clippy tasks; `mise run trip-wires`; `mise run doc`.

## §6. Speed

A write costs one more read of the stamp and no more archetype moves than main, which already inserts box and generation as one bundle. A read costs one more lookup. The sweep is one pass over the holders of each type, with no structural change on an unchanged tree.

Release build, `layout_tree` only, on 1,000 and 10,000 element trees (block, inline text, one flex and one table per 100): 15 alternating pairs against main and an A/A run, 50 passes each after warm-up, median. Limit 1.05. A median from 1.03 to 1.05, or an A/A spread wider than the limit, is settled by retired instructions (`/usr/bin/time -l`, three runs each, median ratio, limit 1.02). Over the limit: stop and report to the PM and Layout; the shape is not changed for it.

| Tree | Case | Main | PR | Ratio | Limit | Instructions (if borderline) |
|---|---|---|---|---|---|---|
| 1k | unchanged frames | | | | 1.05 | |
| 1k | half the tree alternates `display: none` | | | | 1.05 | |
| 10k | unchanged frames | | | | 1.05 | |
| 10k | half the tree alternates `display: none` | | | | 1.05 | |

Counts recorded with it: visited, removed and demoted per pass (unchanged frames: removed 0, demoted 0). Machine and toolchain version go in the same record. The table is filled before the PR is opened.

## §7. What the next plan may rely on

For the frame-reuse plan (`2026-12-frame-reuses-published-pass.md` on branch `frame-reuses-pass`; its I1 and cells S3, S4): a pass reads no output of an earlier pass, for the six types of §1.1 and for fragments; a second pass over the same inputs gives the result of the first (S1). Not covered here and named there: nodes that layout makes (table wrappers), and the `ComputedStyle` writes of §1.1's last row.
