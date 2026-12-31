# C-1 — addressing inline boxes finalized by column layout

Draft 5, parent #1679 (384966145). See the [parent plan](2026-12-inline-across-columns.md)
for the unit boundaries. This PR covers the index, picking and CSSOM
only. Expectations are derived from source, pending execution.

## §1. Failure and source of truth

Inside a paragraph put a link on two lines in two 100px columns separated by 20px, one line
per column. With 40px and 60px of text the two local x intervals are
[0,40) and [120,180). Today the second background can paint but a click
at x=150 goes to the enclosing block. The client list misses the second
piece. A sliced image restarts and both pieces retain all four corners.

- In elidex-layout-block, inline/pack/boxes.rs keeps the first published
  box of a continued inline. Its attach_flow_rects also records **each**
  fitted line’s range on its line. A start is keyed by
  the box element, which may differ from the text owner.
- inline/reconcile.rs publishes whole runs directly. For broken runs
  elidex-layout-multicol/src/lib.rs commit_columns consolidates retained
  groups by run key into InlineFlow.fragments. Those lines already include
  column placement. InColumn alone cannot locate every piece of an inline.
- elidex-render/src/builder/paint/inline_box.rs reconstructs the right
  rectangles but begin_fragment discards the preceding lengths. In
  elidex-layout/src/hit_test.rs the single box rejects later points before
  the line filter. In elidex-dom-api/src/element/layout_query/rects.rs the
  line list passes no column to viewport_transform. Passing a bare column
  number there would still fail for an inline without a block fragment
  of its own (elidex-ecs/src/dom/geometry.rs).

Only commit_columns creates an indexed flow. The existing writers of
LayoutBox and InlineClientRects stay intact for all producers. They still
describe only the first column of a continued box. When every referenced
flow has a current entry for the box, the complete sequence takes precedence.
Otherwise use the original answer for the entire box. C-1b covers ordinary
blocks and standalone pagination separately. Direct multicol children keep
their first-column geometry until the producer in parent §4 exists.

## §2. Intersections

Five invariants meet in this change.

| Invariant | Interaction to verify |
|---|---|
| Flow lifetime | Replacing or removing a flow also replaces or removes every address in it. No callback repairs box state. |
| Original geometry | Preserve each old writer and its output even for an indexed box. A stale key restores the same answer as the parent. |
| Whole-box selection | Validate every key before any callback, including a first-piece read. Never combine a prefix from one source with a suffix from the other. |
| Content order | Fragment ordinal and line order survive replacement, reversed coordinates and repeated column numbers. |
| Shared geometry | Picking, offsets, diagnostics and CSSOM use the same line ranges. Projection, clipping and scroll operate in their respective spaces. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSSOM View §5 Extensions to the Document Interface | elementFromPoint step 2 | visible piece, gap | hit_test_subtree | current layers | yes |
| CSSOM View §6 Extensions to the Element Interface | client list step 3, bounding union | zero, one, many | client_rects | missing column deferred | yes |
| CSS Transforms 1 §3 The transform Property | transform reference geometry | invertible, singular | viewport_transform | existing support | yes |
| CSS UI 4 §6.2 Exclusion from Hit-testing | subjects and descendants | auto, none | can_be_hit | yes | yes |
| CSS Multicol 1 §6.1 Spanning An Element Across Columns | column sets | repeated ordinals | commit_columns | existing placement | yes |

K=4, M=5. Apply the parent split. Change the readers together so the
link's client list and actionable pieces agree. CSS labels require
manual verification. Markup controls nesting and line count. Use
existing ancestor limits, checked indexing and monotone successors.

## §4. Addresses owned by the published flow

### 4.1 Publication and lifetime

Keep the parent’s ColumnFlowSlice transport, balance probes, clearing,
ordinary InlineFlow::single and page replacement. In elidex-layout-multicol
src/lib.rs commit_columns, build each consolidated InlineFlow before its
existing definitive put. Only that constructor sets the flow’s column
publication metadata (writing axis). An ordinary flow
can acquire a column number later. A number or a fragment count cannot
establish publication. With multiple contributors excluded, fragment order within one run
is sufficient. No cross-run source rank is needed.

Each InlineFragment with starts maps a box entity to its first (line,
slot) in that fragment. Build the map backwards, linking each start to
the previous head for that box. A successor stays within the fragment.
Keep paint ordinals independent. Empty maps and ordinary flows allocate
no table storage. Use the fragment ordinal in the flow even when two
column sets use the same number. Store no copied geometry in the map.

Each participating box gets a pass-stamped run key. Register that
component in layout_output.rs, sweep, clone exclusions and bit tests.
A definitive LayoutBox put clears the key in the common output stamp.
Neither moves through output_mut nor probes sever it. This applies even
when the old run still contains the owner. Never rely on a producer
calling an invalidation helper. Re-register only after final placement.

Group current contributions by owner before registration. If two distinct
runs contribute to one placement, including an ordinary run alongside a
split one, leave the box unindexed. Current layout does not split a box
across runs. #11-block-in-inline-anonymous-block-split must enumerate all
contributions together before enabling that case. A different placement
replaces the previous one, even in the same pass. No key stores an
address, rank, outcome, rectangle or validity flag.

Remove the draft's InlineRunOutput, InlineEnd, retirement and legacy
list reconstruction. Remove the candidate plumbing in InlineLayoutResult,
StackResult and LayoutOutcome. Restore the parent’s output inventory
entry for ColumnFlowSlice. Preserve the existing write, shift and removal
of LayoutBox and InlineClientRects byte for byte. No deferred or second
writer, even for direct children or boxes with no group key.

Remove the draft's direct collection in multicol/src/fill.rs. Restore
the final suffix D assertion in multicol/src/tests/fill.rs and the
ColumnFlowSlice checks in layout/tests/intrinsic_pr1.rs. Both probes
preserve the carrier and the definitive pass clears it. Replace the
outcome.column_runs move in layout/mod.rs with the owner shift in §4.3.

### 4.2 One selection function

After checking publication for the requested screen or page, resolve
the box’s run key against current pass outputs. Require
the run to exist, carry column publication metadata and contain the
box in at least one fragment of the requested generation. A fragment
without this box is normal. Validate head bounds and identity. If validation
fails, return the original reader for the whole box before yielding
a single rectangle. A missing screen pass keeps the existing unavailable
result. A page lookup never borrows geometry from a different page.

For success, walk each matching fragment once in storage order, following
strictly increasing checked successors for this element. A malformed
successor invalidates the whole selection before the first callback. Use the same resolved view for
the first piece and full enumeration. First-piece reads may stop after
the first callback only after checking every key. Never select again
inside a hit or between the first and subsequent pieces. On fallback
preserve the original InlineClientRects, LayoutBox and block fragment
paths, including single-line absence of InlineClientRects.

### 4.3 Live positions and painting

Resolve the range from the addressed member on its current line. A
memberless piece uses the line’s own inline origin. Shift that origin
with the line. Avoid a distance from the first member of a different
line. Keep the block offset relative to line.block_start and swap axes
for vertical writing. Both painting and readers use this conversion.
Do not add column displacement or legacy shifts a second time.

Relative positioning in layout/mod.rs starts shift_descendants at the
owner's children. The paragraph itself holds the pending ColumnFlowSlice
from block/children/stack.rs. Before fill.rs takes its groups, shift
that owner's pending lines once by the relative delta on definitive
placement. Extract the slice shift in block/children/shift.rs for both
callers, using shift_lines with the owner's writing mode. Keep the
existing descendant walk and legacy rectangle movement unchanged. A
probe leaves the carrier untouched.

An empty line inside a retained group may carry geometry without a
paint event. Limit extra blank-line recording to split runs. C-3 owns
entirely discarded memberless columns. C-2 owns decoration continuity
and N2a adds ancestor starts to the same fragments.

Ordinary pages keep their original geometry readers. One paint precision
change is intentional. A first-line indent of −134217728px can round a
later link background from x=10 to 16 on the parent. Assert the new
background starts at 10, matching the glyph and hit rectangle.

## §5. Readers

### 5.1 Picking

In hit_test_subtree handle an addressed inline before of_child can reject
the entire subject based on its first column. For each piece use
ColumnEffects::of_part with ColumnPart::Line(run, column), as painting
does. Start at the matrix and missed-clip depth outside that open box.
Apply the piece's ancestor transforms, perspective and clips exactly
once, invert for point_in_drawn and test the piece directly. A singular
or clipped piece skips only itself. Preserve the inherited outer clips.
Without active effects use the current transform. Never prefilter by the
first LayoutBox or by a union. Preserve existing fixed/scroll coordinates,
can_be_hit and stacking traversal. Within one subject prefer its last eligible piece. Across subjects
retain tree traversal and the known overlap difference in parent §4. Restore the clip stack after each test. Descend
once through the open box even if its own pieces miss or pointer-events
is none. Children still select their own columns. Do not synthesize
a second target for text.

### 5.2 Geometry

After refresh_boxes, use the same addressed pieces in client_rects.
Extend BoxTree viewport projection to accept the source ColumnPart as
well as the subject and its rectangle. Use the line part when selecting
the ancestor fragment in the matching container. Resolve outer containers
through their own column_of lookup, never reuse an inner numeric column.
Keep the node path for ordinary boxes. Apply transforms to corners before
taking each axis-aligned bound. Reuse bounding_client_rect's existing
union and all-degenerate behavior. Keep offset_bounds and first_border_box
on the same ordered document-space pieces without viewport transforms.
After offset_from_parent reads the subject's first box, use the parent
search directly so find_offset_parent does not fetch it twice. Keep the standalone
offsetParent check for a missing subject box.
Use that index for shell screen/check.rs diagnostics too. Resolve the subject transform against its painted border box and test containment against each projected line. Non-atomic inline client_size stays zero. These
consumers keep the first-column LayoutBox as on main:

- scrollIntoView in layout_query.rs
- #fragment navigation in content/scroll.rs
- accessibility bounds in a11y tree.rs
- scrollWidth and scrollHeight via padding_box in layout_query.rs
- IntersectionObserver and ResizeObserver in vm/host via shell delivery

For a future real block split, offsetWidth must also include nonzero
block fragments (CSSOM View §7 offsetWidth step 2). Keep this reader
separate from the client list union. Preserve the existing
no-screen and no-layout outcomes.

## §6. Verification before and after

Use explicit line breaks and a deterministic face. For the 20px horizontal
fixture assert ascent minus descent equals 20px on the first available
face as well as line-height 20px (pack/boxes.rs fit_content). For vertical
lines set font-size to 20px. Verify the
fixture really has two committed columns and identify the flow owner
before checking any expected pixels. Coordinates below are relative to
the column container, before scrolling. Compare these separate baselines
with the candidate on the same paragraph-wrapped link fixture.

| Revision | Expected before the fix |
|---|---|
| main 81c907c99 | First LayoutBox or InlineClientRects retained. The second rect and link hit are missing. No inline background is drawn. |
| parent 4fd080ac9 | The same geometry and hit failures. The background now paints but slice restarts in each column. |

On both bases expect failures for the same link's second rectangle,
180px union width and second-column hit and navigation. A span first
appearing in column two can already win there and serves as a control.
An uncancelled primary click searches ancestors for href (link_nav.rs).
Focus uses the raw hit and form selection uses the control.

Current layout cannot split this link into two runs around an internal
block. children/stack.rs splits container children and ecs/column.rs
classifies the inner block as inline here. Real generation belongs to
#11-block-in-inline-anonymous-block-split. Use synthetic flows below.

In elidex-render builder/tests/columns/runs.rs keep the corner probes in
check_split_span and require an empty wrong_hits list after the hit fix.
Keep inline_slice_continues_across_columns ignored until the direct-child
flow is supported, then remove the ignore and verify its corner assertions.
Separately exercise a direct preformatted link with four line widths
40, 10, 40, 10 and two lines per column. Its group key is discarded in
multicol/src/lib.rs. Assert exactly two client rectangles of widths 40
and 10 and a miss at x=30 on line two.
For decreasing x, feed the reader already positioned coordinates
(x=120 then x=0). Actual RTL placement is outside C-1.

| Case | Oracle |
|---|---|
| Link, two columns, line height 20, §1 widths | Rects (0,0,40,20), (120,0,60,20). Bounds (0,0,180,20). Hits (20,10) and (150,10) find the link. (80,10) and (110,10) miss it. Exercise a real click and navigation as well as the layout hit. |
| §1 paragraph with margin:0, position:relative and left:10px | Paint glyphs and backgrounds at x=10 and 130. Expect client rectangles (10,0,40,20) and (130,0,60,20). Hits at x=45 and 185 on y=10 find the link. Points at x=5 and 125 miss. Repeat after a probe to exclude a doubled shift. |
| Paragraph, three columns, auto and balance | Assert three pieces. Click in columns two and three and verify link navigation, gaps and bounds. |
| Hand-built split link | Register two distinct contributing runs in both orders, including an ordinary run paired with a split one. Use only the legacy answer. |
| Ordinary inner span alone in column two | Hit the span and verify ancestor link activation. Escalate failed activation before claiming closure. Missing outer geometry belongs to N2a. |
| Inner display:contents | Text style owner differs from box owner. Check the box target and rects. |
| No columns | Compare one and several lines, forced blank within a retained group, vertical and justified text and transparent links with prior geometry. |
| Margin collapse and page republication | Move after fitting. Compare glyph, background and hit at the new point. Old point misses. Inspect page-local geometry without exposing printed output to screen CSSOM. |
| Transform and clipping | Translate only the second fragment's reference box, rotate an ancestor and scroll the viewport. Compare all projected corners to paint and inverse hits. Clip the first piece entirely, retaining both client rects. |
| Overlap and exclusions | A later overlay wins. Hidden or pointer-disabled inline does not win. An enabled descendant can still win. A clipped or singular first piece does not veto a visible second piece. |
| Forced empty line, atomic-only, contents, positioned and legacy controls | Keep zero-sized CSSOM entries and prior fallback geometry. No extra backgrounds, glyphs or atomic draws. |
| Spanner between column sets (CSS Multicol 1 §6.1) | Restart the column number at zero after the spanner. Check both sets keep their own line origins and effects. |
| Nested columns, float, inline-block and relative child | For each wrapper apply an outer translation, clip and viewport scroll. Check both projected corners and inverse hits against the once-transformed positions. A point inside only the twice-transformed area misses. CSSOM retains clipped rectangles. |
| Rebalance, resize to one line, remove and reinsert, clone, probe, print twice | No stale addresses, duplicate fragments or cross-page prefix. Repeat with nested columns sharing column numbers. |

Use the IFC axes for vertical writing. Check post-move positions for
relative children, floats and inline-blocks, including block_only margin
collapse which still moves the flow. Ancestor ScrollState remains a
known difference between geometry and hits. Use viewport scroll only.

Pin one temporary regression with a preformatted link starting with a
newline at the column break and A in column two. Main returns a zero-width
first getClientRects entry and offsetLeft of column one. C-1 drops that
entry because the empty group is discarded. A becomes first and offsetLeft
moves to column two. Assert this change explicitly and restore both main
expectations in C-3 when empty fragments exist. Never splice in legacy data.

Unit tests in ECS cover address validation, sweeping and movement. Layout
and multicol tests cover publication and picking. DOM API tests assert
the exact list, offsets and union. Compare rendered output with the
parent except for the precision and relative paragraph corrections in §4.3. C-1 leaves slice and clone unchanged. Include a shell
page test to connect a second-column click to its link. Run affected
crate tests and clippy with all features, formatting, trip wires, ECS
and render ratchets and their tests. Check unchanged ordinary pages and
the column fixtures with and without backgrounds.

### 6.1 Required replacement and fallback tests

| Case in the same pass | Expected answer |
|---|---|
| Replace an indexed run with an ordinary flow containing the same box | Original geometry, including a second line missing from the first old head. |
| Remove the flow or despawn its run | Original geometry, with no dereference of the stale entity. |
| Reuse the key for a column flow containing another box | Original geometry of the queried box. The new owner reads its own pieces. |
| Keep the old run alive with X still present, then place X as a block, in an ordinary run or in another split run | Only the last placement answers offsets, list, bounds and hit. Never remove the old flow by hand. |
| Direct definitive LayoutBox put on X | Its run key disappears without producer assistance. A move and a probe preserve it. |
| Replace with a new indexed flow for the same box | Read only current addresses. Repeat publication without duplicating the key. |
| Relative preformatted link with 1111, newline, 1, newline and a block span containing 1111, newline, 1 | Two 20px lines per column and orphans/widows 1. The link has no group key. Keep widths 40 and 10 in column one. The second line misses at x=30. |
| Refill a two-line link from two columns to one and back without changing pass | Exercise mid_break_flow.rs height changes. Check both lines, second hit and offsets in both directions. Include a block replacement with a distinct owner and run key. |
| Ordinary table track widths 40px and 120px | Restore the parent's component-presence test. Only the wrapped case has InlineClientRects. |

Show an empty diff for assign_inline_layout_boxes against #1679, including
its one-line removal branch. Compare that function with the pre-move
writer on main separately from the file move. Inspect changes to all
InlineClientRects put, take and shift sites. Verify no new writes outside
fixtures. Exercise the list through the registered DOM handler because
the VM lacks getClientRects. Use the bound VM for bounds, offsets,
script edits and click navigation.

## §7. Cost and delivery

For L lines and S starts, build fragment tables and successor links in
expected O(L+S). Count run-key checks, fragment lookups and visited
pieces separately. For one run, F fragments and K returned
pieces, allow O(F + K) work before ancestor effects. Verify
that doubling blank prefixes does not add a scan for each returned piece.

Compare identical real layout fixtures against the parent with 64 and
128 owners, first pass and warmed passes. Count allocator requests,
requested bytes and archetype growth excluding style and fixture setup.
Report ordinary pages separately from split flows. Require no additional
ordinary-page allocations. Confirm no ordinary fragment allocates a
head table and no box receives a run key on those pages. Measure actual
column layout including temporary tables and vector spills. Remove the
mock allocation of provisional line lists from the unit test.

Record before/after size_of for InlineFlow, its fragment and each start.
Multiply deltas by live vector capacities and inline counts without
double-counting embedded storage. Include single-fragment flows with
empty tables and starts without successors. On ordinary pages replay
the same hit and miss points on both builds. Report keyless lookup
counts per hit query and elapsed time over repeated batches separately
from layout. Count subject lookups for offsetLeft and offsetTop too.

Estimate 350–500 added production lines relative to #1679. The independent
plan review precedes implementation. Keep C-1b separate.
