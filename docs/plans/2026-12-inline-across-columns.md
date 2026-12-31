# Inline boxes across columns — parent plan

Draft 2, 2026-12-31. Base 4fd080ac9. The implementation review covers
[C-1](2026-12-inline-across-columns-c1.md) only. The remaining units need
their own plans. Predictions below come from source inspection.

## §1. Contract and boundaries

A link inside a paragraph can occupy three columns. On main 81c907c99
only its first column has client geometry and hits. The parent branch
adds backgrounds in later columns, so a visible part of a link can
still be unusable. A persisted InlineFlow already carries the pieces
for block-contained runs. Each committed flow fragment
owns its box addresses. A definitive box placement carries at most one run key. Readers validate
its flow before returning any piece. Multiple contributors use legacy geometry.

| Unit | Owns | Does not wait for |
|---|---|---|
| C-1 | Publish the box index only for runs finalized by column layout. Hit testing, getClientRects and getBoundingClientRect consume it together. | Direct children of multicol, cross-column decoration, missing outer boxes |
| C-1b, after C-1 | Extend publication to ordinary blocks and separately paginated runs. Start the independent plan review with the two non-column regressions below. | Decoration across printed pages |
| C-2, after C-1 | Join slice across all runs and columns of a box in index order. Clone stays local. Keep parent cut edges and element image direction separate. | Printed page joining |
| C-3, after C-1 | Retain even a memberless column with a movable line origin and a zero-width client fragment. | Changes to ordinary line breaking |
| N2a + L, after C-1b and their other prerequisites | Extend the same flow records and index with ancestor contributions. N2b follows for new boxes. | A second ancestor index is unnecessary |

Column placement builds addresses as part of the consolidated flow.
Ordinary block layout and standalone pagination keep their existing
producers. The original LayoutBox and InlineClientRects writers remain
unchanged for every producer. A missing, ordinary or nonmatching flow
selects the original geometry for the entire box, even with valid siblings.

C-1b's first two controls are a centered horizontal half-scale on lines
of width 40 and 20, and opposing relative shifts of 134217728px on a
10px-indented link. Verify paint, viewport geometry and picking together.

## §2. Intersections

Rows combine the number of runs, retained fragments, memberless pieces
and nested ownership. Columns are the four consumers. Content order is
run document order, then flow fragment order, then retained line order.
Use the same sequence for decoration, including a box interrupted by a
block. A cut does not restart the prefix at a run boundary.

| Shape | Hit | Client list | Bounds | Decoration |
|---|---|---|---|---|
| One run, one fragment, several lines | Only actual lines | One per line | Union after projection | Retain local joining |
| One run, multiple columns | Any eligible column | Own column transform per piece | Gaps may be inside bounds | C-2 carries prefix through clipped columns |
| Multiple runs, multiple columns | Test both sides of a synthetic split (C-1 §6) | Concatenate in run order, no block rect | Union of inline pieces | C-2 shares one box prefix |
| Empty middle column with visible ends | No area in middle | C-3 includes the zero-width entry | Preserve degenerate rules | No paint start from empty content |
| Inner span alone in later column | Target span, activation reaches link | Outer contribution awaits N2a | Same coverage as list | N2a adds outer coverage |
| Multiple runs, nested owners, empty column | Keep descendants reachable | Merge by box, retain empty ordinal in C-3 | Same sequence | C-2 uses the shared sequence when later units add entries |

## §3. Spec coverage map

Checked via webref headings and bodies. CSS2 Appendix E uses the
painting-order anchor. CSS labels require manual verification.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Multicol 1 §2 The Multi-Column Model | column progression | physical and logical order | multicol fill.rs | RTL placement separate | yes |
| CSS Multicol 1 §6.1 Spanning An Element Across Columns | column sets | before and after spanner | commit_columns | existing placements | yes |
| CSS2 §E.2 Painting order | step 7 inline order | same and different owners | builder/inline_flow.rs | cross-owner order separate | yes |
| CSSOM View §5 Extensions to the Document Interface | elementFromPoint step 2 | eligible pieces | hit_test.rs | existing layer order | yes |
| CSSOM View §6 Extensions to the Element Interface | client fragments and union | normal and degenerate | layout_query/rects.rs | C-1 and C-3 | yes |
| CSS Transforms 1 §3 The transform Property | projection | invertible and singular | dom/geometry.rs | existing support | yes |
| CSS UI 4 §6.2 Exclusion from Hit-testing | pointer-events | auto, none | hit_test.rs | yes | yes |
| CSS Break 3 §5.4 Fragmented Borders and Backgrounds | cut sides | slice, clone | builder/paint/inline_box.rs | C-2 | yes |
| CSS Break 3 §5.4.1 Joining Boxes for slice | join columns then lines | writing modes and directions | Joined | pages separate | yes |

K=6, M=9. Split into C-1, C-2 and C-3. Leaving either picking or
geometry on the old path in C-1 would make a visible link report the
wrong target or an incomplete client list. Decoration and absent
fragments have independent failure cases and separate acceptance tests.

## §4. Known differences and ownership

- Direct multicol children lack the flow carrier at the container boundary
  (elidex-layout-multicol/src/lib.rs, discarded ColumnFlowSlice).
  `#11-multicol-direct-inline-flow` owns auto and balance for that shape.
  Keep inline_slice_continues_across_columns ignored until its direct-child
  producer exists. Test C-2 inside a paragraph independently.
- For `#11-inline-fragments-stop-at-first-column`, use one address sequence
  for the existing lines. Storage inside FragmentContent belongs separately
  to `#11-fragment-inline-lines`.
- `#11-nested-inline-has-no-fragment` owns missing ancestor rectangles.
  `#11-static-stacking-context-paint-level` owns ordering across boxes.
  A child overflowing column one can win over the parent painted in
  column two because hit traversal still visits the child after the parent.
  Test both overlap directions as known differences, without changing layers.
- `#11-vertical-rl-reversed-block-progression` owns RTL column placement and
  rules. For decreasing x supply positioned coordinates to reader tests.
  `#11-inline-slice-across-pages` owns joining across printed generations.
- C-2 checks lengths 40,30,60 across runs and columns. Expected prefixes
  are 0,40,70 or reversed starts 90,60,0. Check gradient, image, corners,
  opposite parent and element directions, vertical lines and local clone.
  C-3 checks preformatted A, blank, B with one line per column. The
  middle rectangle must move with its column even without a member.
