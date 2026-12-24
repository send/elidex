# Grid block size: row heights, the grid's own height, and the minimum of flexible tracks

Per-PR plan, Layout lane, planning base main 0cea50198. It crosses docs/plans/2026-12-intrinsic-contribution-producer.md
("the intrinsic plan") and docs/plans/2026-12-flex-baselines.md ("the baseline plan", read at 58113df80). Slots:
`#11-grid-flexible-rows-in-indefinite-height`, `#11-grid-container-min-max-height-not-applied`, and row 5 of
`#11-intrinsic-contribution-producer`. The PRs are G0 to G4 (§7) and change crates/layout/elidex-layout-grid/src.
Three PRs of the lane landed before G0: collapsed flex items (#1231), flexible lengths (#1235), and geometry PR 2
(#1240, docs/plans/2026-12-block-level-inline-geometry.md), which brings `limits_by_parent` of `UsedAssignment` and
`for_box` of `AxisSizing`. G0 to G3 land before FB-1 of the baseline plan; G4 is the next grid PR after
`#11-min-size-initial-value-auto` (owner L1). Measured values are from
handoff/layout/grid-block-size-main-values-0cea50198.log of the PM's records: 78 pages, 61 differ from the
specification. A page of that log is written "log page G2", so that it is not taken for a PR. "Derived" marks a
value worked out by hand and not run.

## §1. What changes

| PR | An author sees |
|---|---|
| G0 | Nothing but one repair: `repeat(auto-fit, minmax(100px, 1fr))` fills the grid. The layout also counts a subgrid's padding once (see below). |
| G1 | `auto` rows and columns share the space that is left (`align-content` / `justify-content` of `normal` or `stretch`) where the size is definite; a `0fr` track takes none of it. `max-height` works beside `height`. |
| G2 | `min-height` and `max-height` of a grid work; a scrolling item in a row that is too high for the grid scrolls. `1fr` and `auto` rows, `align-content` and a percentage `row-gap` use the limited height: `display: grid; align-items: center; justify-items: center; min-height: 100vh` centres its item in the window (the shorthand `place-items` is not parsed: `#11-place-alignment-shorthands-missing`). A vertical grid obeys `min-width` and `max-width`. |
| G3 | A `1fr` row in a grid with `height: auto` is as high as its content. Today it is 0 and the content overflows. |
| G4 | A `1fr` track is not smaller than the content of an item with `min-width: auto` / `min-height: auto`: `1fr 1fr` columns of 100px with an 80px box give 80 and 20. |

**`subgrid` is not visible to an author yet.** `resolve_track_list` of elidex-style has no arm for the keyword, so
`subgrid` written in CSS computes to one `auto` track: `#11-css-property-handler-dual-implementation` (L1). What G0
and G2 change for a subgrid is right in the layout and shows once that slot is repaired. The subgrid pages of §5
are measured with `GridTrackList::Subgrid` written into the computed style by the test.

| Cause on main, read in the source | PR |
|---|---|
| **R3.** Every caller passes `stretch = false`. `stretch_auto_tracks` selects by `intrinsic`, so it would also stretch `min-content`, `max-content` and `fit-content()` tracks | G1 |
| **R2.** `layout_grid` takes `used_block.unwrap_or(total_row_size)` as its block size and applies no limit; `resolve_explicit_height` applies none to a stated height (G1) | G2 |
| **R4.** With an indefinite height a percentage `row-gap` resolves against `total_row_size` | G2 |
| **R1.** `initialize_track` gives `Fr` a base of 0 and `intrinsic: false`; `layout_grid` passes `block_available.unwrap_or(0.0)` and sizes the rows once, where §12 finds the size first and then sizes the grid in it (G2); `distribute_fr` has only the definite case of §12.7 | G3 |
| **R5, found here.** `effective_non_fr_size` returns a track's growth limit whenever it is finite, so the result of `maximize_tracks` is not used (§12.6) | rows: G2. Columns: slot, §8 |

## §2. Coupled invariants

- **A. One path.** Both axes, both phases (§4.1) and the measure size tracks by one `resolve_tracks`. An indefinite
  space is `None` in it.
- **B. The box and the tracks agree.** The tracks of phase 2 stand in the content block size that the box reports.
  The grid's limits are applied with one result: between the phases by the grid, or by the parent that assigns the
  size. Where both do (a positioned grid, limited in the parent's measurement and again by the parent), they agree.
- **C. The number of layouts.** Track sizing is arithmetic over contributions that main already has.
- **D. No page is worse than main after any PR**, by three measures: the box of the grid, the place of what
  follows it or stands in a later track, and overlap of items. Three kinds of exception are accepted (§7).
- **E. One reading of the minimum.** Flex and grid read the computed `min-width` / `min-height` as it is.
- **F. Known and definite.** Free space, gaps and alignment read a known height. A percentage needs a definite one.

| Pair | Where they meet |
|---|---|
| A × B | Phase 2 gets one space: the assigned used size, or the stated size, or the result of phase 1 between the limits. The limits are no input of `resolve_tracks`. |
| A × C | Phase 1 and phase 2 are two calls on the same contributions. No caller lays an item out between them. |
| A × D | `compute_grid_intrinsic` calls the same function with `Some(0.0)`, as main; there a flexible track keeps its infinite growth limit, so the C pages do not move here. |
| A × E | Only `minimum_contribution` (NEW, G4) reads the automatic minimum. Until G4 `minimum` of `TrackContribution` (NEW) is set only where a stated 0 and the initial 0 give the same number (§4.4). |
| A × F | The function takes one space. Which height the caller may pass as a percentage basis is the caller's question (FB-2). |
| B × C | The grid's height is known after phase 1, so the limited height costs a second call, not a layout. |
| B × D | The minimum clause of §12.8 is phase 2 running in the limited size, not an input of the step. So stretching (G1) is before the limits (G2), and a grid with `min-height` gets its box and its rows in one PR. The limits (G2) are before flexible rows (G3): B4 goes from 40 to 100, not by 240. |
| B × E | In phase 2 the base of a `1fr` row is the minimum contribution of its item (§12.5). Until G4 the content size stands in for it where the automatic minimum is not 0 (§4.4). |
| B × F | The result of phase 1 is known and not stated. Phase 2 uses it for `fr`, gaps and alignment (§12 step 3). |
| C × D | The count test of log pages A3 and E1 runs in every PR with main's numbers. |
| C × E | G4 computes the minimum from numbers that the row measurement and the column probes give today. |
| C × F | A child with `height: 100%` sees the row in the final layout only. The row measurement has no block size. |
| D × E | With the initial value 0, G4 would move pages that are right before it. So G4 waits for L1's slot. |
| D × F | A height that flex sets stays definite until FB-3, and its grid keeps the one run of main. An item that crosses a flexible row is counted the same way in that run as in the measurement before it (§4.4), or the rows would not fit the height that the measurement gave. |
| E × F | Do not meet: the minimum is a property of the item, the height a property of the container. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS GRID 2 §12 Grid Layout Algorithm | steps 2 and 3 | find the size (phase 1); size the grid in it (phase 2); a stated or assigned size: phase 2 in it | `layout_grid` (G2) | ✓ | yes |
| CSS GRID 2 §9 Subgrids | the subgridded dimension | "as are any specified width/height constraints": no stated size and no limits on that axis (G2); the edges count once (G0). Not in the two column probes for the item's own inline axis: S4 (§4.2) | `for_box` of `AxisSizing`; `GridItemSizing::resolve`; `layout_grid` | ✗ | yes |
| CSS GRID 2 §12.1 Grid Sizing Algorithm | steps 1 to 4 | columns, then rows (main). Steps 3 and 4, "re-resolve […] (once only)" where a min-content contribution changed: not built, slot (§8) | `layout_grid` | ✗ | yes |
| CSS GRID 2 §12.2 Track Sizing Terminology | min and max track sizing function; available grid space; free space | `<flex>` and `fit-content()` have the minimum `auto`; definite, indefinite; "clamp the available grid space" | `initialize_track`; `layout_grid` | ✓ | yes |
| CSS GRID 2 §12.4 Initialize Track Sizes | base size and growth limit | fixed, intrinsic, flexible (also `0fr`, G1) | `initialize_track` | ✓ | yes |
| CSS GRID 2 §12.5 Resolve Intrinsic Track Sizes | steps 2 to 5 | step 4 under a max-content constraint (phase 1) and from `minimum` (phase 2), G3; steps 2 to 4 with minimum contributions in every definite space (G4); step 1 not built: `#11-grid-track-sizing-ignores-baseline-shims` | `resolve_intrinsic_sizes` | ✗ | yes |
| CSS GRID 2 §12.6 Maximize Tracks | grow to the growth limit | indefinite: right on main; definite, and the redo at a maximum: rows in G2, columns R5, slot | `maximize_tracks` | ✗ | yes |
| CSS GRID 2 §12.7 Expand Flexible Tracks | used flex fraction | zero; definite (main; phase 2); indefinite (phase 1, G3); the redo at a limit: the size of phase 1 between the limits (G2) | `distribute_fr` | ✓ | yes |
| CSS GRID 2 §12.7.1 Find the Size of an fr | steps 1 to 5 | flex factor sum below 1; restart with inflexible tracks; the crossed gutters | `fr_size` (NEW, G3) | ✓ | yes |
| CSS GRID 2 §12.8 Stretch auto Tracks | divide the free space | `normal`, `stretch`; other values; definite space (G1), also phase 2 (G2); indefinite with a definite minimum: phase 2 in that minimum | `stretch_auto_tracks` | ✓ | yes |
| CSS GRID 2 §6.6 Automatic Minimum Size of Grid Items | the three conditions; the clamp by a fixed maximum | scrollable overflow; no track with an `auto` minimum; several tracks, one flexible. The clamp, and the limited contributions of §12.5 step 2, come with G4 for both phases, but for scroll containers in one row: their limited contribution is in G2 (§4.1) | `minimum_contribution` (NEW, G4) | ✗ | yes |
| CSS GRID 2 §7.2.1 Track Sizes | percentage rows | definite; indefinite: `auto`. Inside `minmax()`: as main until G4 (rows) and row 2 of the intrinsic plan (the measure). The resolution in phase 2 is FB-2's | `percentage_tracks_to_auto` | ✗ | yes |
| CSS GRID 2 §7.2.3.2 Repeat-to-fill: auto-fill and auto-fit repetitions | a collapsed track | "a fixed track sizing function of 0px"; its gutters. The count is AR's | `collapse_empty_auto_tracks` (G0) | ✗ | yes |
| CSS GRID 2 §11.5 Aligning the Grid: the justify-content and align-content properties | align the tracks in the content box | block axis: the space of phase 2 | `distribute_tracks` (G2) | ✓ | yes |
| CSS GAPS 1 §2.3 Percentages In gap Properties | grid | against zero for the size, against the content box for layout | `layout_grid` (G2) | ✓ | yes |

**Breadth**: K=2 specs, M=15 (the rows above)
**Split decision**: single plan, five PRs with one question each (§7)

### §3.1 User-input touch audit

Every site reads author CSS: track lists, limits, gaps, the content distribution properties and item sizes. Not
changed beside them: the number of repetitions (AR of the baseline plan) and `compute_grid_fragmentation`. Not
covered: `fit-content(<percentage>)`, which the style crate resolves against the viewport's width (resolve.rs of
elidex-css-grid) before the grid sees it; its receiver is `#11-grid-fit-content-track-grammar` (L1).

Quoted from `webref body css-grid-2 <anchor>`:

- §12 (`layout-algorithm`): step 2 "Find the size of the grid container, per § 5.2 Sizing Grid Containers", step 3
  "Given the resulting grid container size, run the Grid Sizing Algorithm to size the grid."
- §9 (`subgrids`): "the align-self/justify-self properties on it are ignored, as are any specified width/height
  constraints." §7.2.1 (`track-sizes`): "then the <percentage> must be treated as auto".
- §12.5 (`algo-content`), step 3.3: "if the grid container is being sized under a max-content constraint, continue
  to distribute extra space to the base sizes of tracks with a min track sizing function of auto or max-content, to
  accommodate these items' limited max-content contributions." Step 4 repeats step 3 for "all items that do span a
  track with a flexible sizing function while distributing space only to flexible tracks".
- §12.7 (`algo-flex-tracks`), where the grid would cross a limit: "then redo this step, treating the free space as
  definite and the available grid space as equal to the grid container’s inner size when it’s sized to its
  min-width/height (max-width/height)."
- §12.8 (`algo-stretch`): "this step expands tracks that have an auto max track sizing function by dividing any
  remaining positive, definite free space equally amongst them. If the free space is indefinite, but the grid
  container has a definite min-width/height, use that size to calculate the free space for this step instead."

## §4. Design

Track sizes are local values of one call of `layout_grid`. Nothing is kept on the entity or beside the tree; the
grid reads `ComputedStyle` and writes `LayoutBox`, as main (ECS design: the layout phase owns its values).

### §4.1 The shape of `resolve_tracks`, and the two phases (decision 1)

One entry for the columns, the rows of both phases and `compute_grid_intrinsic` (ECS design: One issue, one way). It
is called from three places (verified 2026-12-24 via
`git grep -n 'resolve_tracks(' -- crates/layout/elidex-layout-grid/src`: lib.rs lines 337/405, helpers.rs line
704; the hits in track.rs are the definition and unit tests).

```rust
pub(crate) struct TrackInput<'a> {                                   // (NEW, G0) track.rs
    pub(crate) definitions: &'a [TrackSize],
    pub(crate) contributions: &'a [TrackContribution],
    /// Tracks collapsed by `auto-fit`: a fixed size of 0 (§7.2.3.2), and no gutter beside them. That is main's
    /// count; §11.1 keeps one of two gutters: `#11-grid-collapsed-track-drops-both-gutters`.
    pub(crate) collapsed: &'a [bool],
    /// The available grid space (§12.2). `None` is indefinite: phase 1, under a max-content constraint (§5.2).
    pub(crate) available: Option<f32>,
    pub(crate) gap: f32,
    /// §12.6 in a definite space: `true` for the rows; `false` for the columns, which take their growth limits. (G2)
    pub(crate) equal_shares: bool,
    /// Whether a flexible track, too, takes `minimum` (§4.4). (G2; removed by G3)
    pub(crate) flexible_minimum: bool,
    /// The content distribution is `normal` or `stretch` (§12.8). (set by G1)
    pub(crate) stretch: bool,
}
pub(crate) fn resolve_tracks(input: &TrackInput<'_>) -> Vec<ResolvedTrack>
```

Until G3 a `None` space is sized as main sizes its 0: no step 4, and a flexible track stays at its base.
`TrackContribution` gets `minimum: Option<f32>` (NEW, G2), the item's minimum contribution (§12.5). `None`: not
known before G4, and the item is counted as on main. G2 sets it for scroll containers, G3 for more (§4.4); G4
makes it an `f32`.

`ResolvedTrack` keeps the two sizing functions of §12.2 as `min_fn` and `max_fn` (NEW fields in G1, of the existing
type `TrackBreadth`) in place of `intrinsic: bool`: `Fr(f)` is (`Auto`, `Fr(f)`), `minmax(0, 1fr)` is
(`Length(0)`, `Fr(1)`), `fit-content(x)` is (`Auto`, `FitContent(x)`). From G1 a track is flexible if `max_fn` is
`Fr`, so `0fr` is flexible (§12.1: "A flexible sizing function (<flex>)"), with no branch of its own (PM 3100);
main tests `fr > 0.0` and gives `0fr` the free space as if it were `auto`. G1 changes who takes the free space
(§12.6, §12.7), not the growth limits that `initialize_track` sets: `minmax(0, 0fr)` keeps its limit of 0, so an
`inline-grid` with that column keeps its width in the measure (condition D). One more field, `written_minimum: bool`
(NEW in G1, removed by G4), is true for a flexible track whose intrinsic minimum is written in `minmax()`: main
gives `minmax(auto, 1fr)` a base and a limit from its items and a plain `1fr` none, and both are (`Auto`, `Fr`).

| Step | On main | In this plan |
|---|---|---|
| §12.4 | exists. A percentage of an indefinite space is `auto` by `percentage_tracks_to_auto` in the caller; a percentage inside `minmax()` resolves against 0 | G0: a collapsed track is a fixed 0. G1: the rewrite of a plain percentage gives a track that is initialized like `auto` (base 0, infinite limit) and has `max_fn` `MaxContent`: sized like `auto` in §12.4 to §12.7 (§12.5: "auto max track sizing functions are treated the same as max-content except where explicitly specified otherwise"), and outside the set of §12.8, where a row that is a percentage must not take the free space. A percentage inside `minmax()` stays as main until G4: by §7.2.1 it is `auto`, but that needs the clamp of §6.6 (rows `minmax(10%, 50px)` with 80px of content are 50 on main, right, and would be 80), and in the measure it needs row 2 of the intrinsic plan (controls in §5). So from G2 `percentage_tracks_to_auto` makes it a fixed 0 for both phases; else phase 2 would resolve it against `content` and move a grid without a limit |
| §12.5 steps 2, 3 | exist. The base takes the min-content contribution. An item that crosses a flexible track is counted for the other tracks it crosses | G2: where `available` is `None`, an item in one row whose `minimum` is `Some` gives a track with an `auto` minimum the limited contribution as its base: max(`minimum`, min(min-content contribution, cap)), the cap being the fixed maximum or the argument of `fit-content()`. Such an item does not raise a fixed growth limit above the base either, in both phases; else phase 2 would share S by other limits than phase 1. A percentage maximum is no cap in phase 1 (§7.2.1), so beside an `auto` minimum `percentage_tracks_to_auto` writes `max-content` and not the fixed 0. G3: an item that crosses a flexible track leaves steps 2 and 3 for step 4 where `available` is `None`, or where its `minimum` is `Some`. In every other space it stays, as main, until G4 (condition D: the page `auto 1fr auto` of §5). There a track with `written_minimum` also keeps main's base and limit (condition D: `minmax(auto, 1fr) minmax(auto, 1fr)` in 100px with an 80px item is 80 and 20 on main, and right) |
| §12.5 step 4 | missing | G3. It runs the sub-steps 3.1, 3.2 and 3.3 in that order, each for the flexible tracks its text names, and each only for what the one before left. 3.1 serves every intrinsic minimum: with the min-content contribution where `available` is `None` (the limited one comes with G4; G2 has it in step 2 for scroll containers in one row), with `minimum` where that is `Some`. 3.2 gives a `min-content` or `max-content` minimum the min-content contribution. 3.3 gives a `max-content` minimum the max-content contribution in every space, and an `auto` minimum only where `available` is `None`. Contributions count less the crossed gutters. The items are taken "together, rather than grouped by span size": a track gets the largest increase that any one item plans for it (the planned increase of §12.5.1), not the sum over items. The space goes by flex factor; where the factors sum to less than 1, that part by factor and the rest in equal parts, and for a sum of 0 (`0fr 0fr`) all in equal parts, so nothing divides by 0. G4: every definite space |
| §12.5 step 5 | exists for tracks that are not flexible. With no contributions it is skipped, and §12.6 shares the space among the tracks | G3. `None`: all tracks, always. `Some`: as main (measurement): `compute_grid_intrinsic` reads the infinite limit of a flexible track as its max-content size, so the C-inline-grid pages keep 300. G1 removes the skip: §12.8 then gives two empty `auto` columns their 150 and 150 |
| §12.6 | R5: every track takes its growth limit. Right where the space is indefinite | G2, for rows in a definite space: equal shares, frozen at the growth limit, and the size is the base that results. Measured contributions make this safe for rows with items in one row. For an item across several rows it is not enough: `resolve_intrinsic_sizes` stops the bases at growth limits that the same item raises afterwards, so two `auto` rows under one 200px item had bases of 0, and in `height: 100px` they would be 50 and 50 where main has 100 and 100. So G2 gives the rest of the contribution to the bases before §12.6, up to those limits: first to the tracks that items give a size, then to the others (§12.5.1 steps 2.2 and 2.3). In the sum of the growth limits every row then has main's size. From G3 this runs in both phases and before step 4, which subtracts these bases from the item that crosses a flexible row: rows `auto auto 1fr`, 200px across the first two and 100px across the last two, are 100, 100, 0. Columns: not changed; slot (§8) |
| §12.7 | the definite case | G1: a flexible track ends at no less than its base, also where the factors sum to 0 (`distribute_fr` returns early there and leaves `size` unset: `minmax(auto, 0fr)` with a 40px item is 40 on main, and stays). G3: the indefinite case. There no space bounds the products, so the fraction is limited to where the flexible tracks sum to 2^26 px: `1e38fr` would make the grid infinite |
| §12.7.1 | exists inside `distribute_fr`; it reads `effective_non_fr_size` | G3: a function of its own, `fr_size(tracks, space)` (NEW), which §12.7 calls for all tracks and per item; per item the space is the contribution less the crossed gutters. A track that is not flexible counts with its size after §12.6, which for columns is `effective_non_fr_size` until the slot of R5. Per item, step 2 raises the sum of the factors to 1 in every restart. In a definite space main raises it once, and a frozen track takes its factor off; that stays until G4 (condition D): `minmax(80px, 0.5fr) 0.5fr` in 100px with 20px of content in the second track is 80, 20 on main, and right, because the `auto` minimum gives that track a base of 20. Without that base the full rule would give 80, 10. In phase 2 after phase 1 the bases are known and the full rule could hold, but that needs a second condition, so main's rule serves there too (page `0.5fr 0.5fr` of §5) |
| §12.8 | exists, wrong set of tracks, never called | G1, after §12.7 |

**The two phases** (PM 3094, PM 3100; specification: §12 steps 2 and 3, quoted in §3.1). From G2 `layout_grid`
sizes the rows by two calls of `resolve_tracks` on the same contributions. `content` is the content block size of
the box.

| | What it does |
|---|---|
| Phase 1 finds the size | `available: None`; percentage rows are `auto` and a percentage gap is zero (§7.2.1; Gaps §2.3). S is the sum of the sizes and gutters. `content` is S between the grid's limits. The redo sentences of §12.6 and §12.7 act here: they name the size, which is the limit that S crosses. Phase 1 keeps no track: the tracks "in that size" are those of phase 2, which runs in the same space |
| Phase 2 sizes the grid | `available: Some(content)`, the gap against `content`, §12.4 to §12.8 from the start. The box, `align-content` and `block_extent` read `content`. It runs for every grid, with a limit or not (specification, step 3): after G3 `minmax(0, 0.5fr)` with a 40px item is a row of 20 in phase 1 and of 10 in the grid of 20 |
| A stated or assigned size | Phase 1 does not give the size; `content` is that size. An assigned used size is a result of phase 1 that the parent kept, and phase 2 runs in it, definite for percentages or not: `AssignedAxis` has `used` without a `reference` for an absolutely positioned box with `height: auto` and for a row's item that is not stretched. Main gives such a box `used_block`; so does this plan |
| A subgridded axis with the parent's sizes | Neither phase. `content` is the assigned used size, else the sum of the inherited tracks and gutters, as main |

Neither phase adds a layout (§4.5). Phase 2 comes with the limits in G2, with minimum contributions for scroll containers only; phase 1 is main's
run until G3. So a grid without a limit does not move in G2: phase 2 in main's S gives main's tracks.

**Places that change so that no second path stays.** lib.rs: both calls; the block that resolves the gap against
`total_row_size` goes (G2: phase 2 has that gap); `collapse_empty_auto_tracks` becomes
`collapsed_auto_fit_tracks` (NEW, G0), which runs before sizing and returns the flags; `distribute_tracks` for rows
runs in the space of phase 2 in every case; `add_subgrid_axis_mbp` and `subgrid_edges` go (G0, §4.7). helpers.rs:
`compute_grid_intrinsic` builds the same input with `available: Some(0.0)`, so its numbers stay main's. One
exception: without an item a `fit-content(x)` column counts 0 there and not x (§12.5 step 5). That zero
is row 2 of the intrinsic plan; its repair there is two calls of this function, one per constraint, with a third
state of the space for the min-content constraint. track.rs: §12.6 to §12.8 move to expand.rs (NEW, G0).
`expand_with_names` keeps `block_available.unwrap_or(0.0)`: the number of repetitions is AR's.

**File sizes** (`git show 0f904578b:<file> | wc -l`): lib.rs 936, track.rs 810, helpers.rs 785,
tests/track_sizing.rs 820, tests/subgrid.rs 903. lib.rs would pass 1000 with the phases, so a PR of its own before
G0 moves the three fragmentation functions (about 250 lines) to fragment.rs (NEW). New unit tests go to
tests/expand.rs (NEW); the subgrid pages of §5 are pages of elidex-layout, not of tests/subgrid.rs.

### §4.2 The grid's own limits (G2)

`layout_grid` reads the limits by `limits` of an `AxisSizing` that `for_box` (geometry PR 2) builds from
`input.assigned`, on the physical axis of the rows, for a horizontal and a vertical grid alike. So a vertical
grid's used width obeys `min-width` and `max-width` without a branch of its own: row 5 of the intrinsic plan. The
grid applies no limit in three cases:

| Case | Why |
|---|---|
| The parent applies them: `limits_by_parent` (geometry PR 2), where `limits` returns none | The measurement of a flex base size ignores the item's limits (Flexbox §9.2 step 3). Without this the base size of a grid with `min-height` would be that minimum after G2 (control page in §5) |
| The size is assigned (`assigned_block.used`) | `content` is that size (§4.1). The limits are in it: the parent applied them (a positioned box), or the grid did in the parent's measurement (a row's item that is not stretched: `layout_items_cross` takes the measured height as it is) |
| The axis is subgridded: `subgridded` of `UsedAssignment` | §9, quoted in §3.1: neither a stated size nor a limit counts on that axis |

**`subgridded: Size<bool>`** (NEW field of `UsedAssignment`, G2; elidex-layout-block lib.rs).
`GridItemSizing` has a field of that name on main, filled from `is_subgrid_cols` / `is_subgrid_rows` of
`collect_grid_items` (a child that is a grid with `subgrid` on the axis, mapped through its writing mode). Where
the area is definite, `GridItemSizing::resolve` already assigns the room of the area on such an axis and reads
neither the stated size nor a limit; that assignment still reaches the subgrid. Where the area is not definite
(the row contribution) it assigns nothing, and the two probes of `measure_item_content` do not pass through it: in
those three places the subgrid reads its own `height` and limits today. So `resolve` copies its field into the
assignment in both arms, and its indefinite arm and the `None` arm of `uses_inner_inline` read it too (an
orthogonal subgrid would else be fitted to its own preferred size there). The two probes set it for the axis that
is not the item's own inline axis. On that inline axis they do not, before S4: an item with `width: auto` reports
the container's width there, so a subgrid on columns with `width: 80px` beside a 50px item would take 300 and
leave 50, where it has 165 and 135 after G1. This is the rest of the §9 row, and S4 receives it. `for_box` reads
the field and gives a preferred size of `auto` and no
limits (block/sizing.rs) (ECS design: the parent's phase owns the assignment). Not `input.subgrid.is_some()`:
absent for a real subgrid while the parent measures, present for a grid that only passes it on. Not
`limits_by_parent`: a flex item keeps its stated size. A grid with `subgrid` and no parent grid gets no such
assignment and reads its size and limits like `none` (§7.2, `track-sizing`: "If there is no parent grid, or if
the grid container is otherwise forced to establish an independent formatting context (for example, due to layout
containment [CSS-CONTAIN-2] or absolute positioning [CSS-POSITION-3]), the used value is the initial value,
none"). An absolutely positioned child is no grid item. Layout containment is not in the style data; when it is,
`collect_grid_items` is the place that reads it.

A stated size comes from `definite_content_size` of the same `AxisSizing`, which clamps, in place of
`resolve_explicit_height` (G1, so that `height: 300px; max-height: 100px` does not stretch its rows to 300 first).
The arm for the depth limit takes `content` as a grid without tracks has it: the assigned used size, or the stated
size, or 0 between the limits; in a vertical grid that is the width (the values of the normal arm). `content`
feeds the box, phase 2, `align-content`, the percentage `row-gap`, `block_extent` of `GridPlacement` and §12.8.
With `height: auto` it does not feed the number of repetitions (AR) or percentage rows (FB-2). A stated height
under a limit is clamped in `block_available`, so it does change the repetitions of `repeat(auto-fill, …)`: right
by §7.2.3.2, which counts what fits the content box.

### §4.3 Stretching `auto` tracks (decision 2; G1)

G1 asks which tracks take the free space: `auto` tracks do (§12.8), a `0fr` track does not (§12.7: its share is 0
times the fraction). §12.8 runs after §12.7 in every definite space: the columns, a stated height, an assigned height with a
`reference` (G1), and phase 2 (G2). Its minimum clause needs nothing of its own: a grid with `height: auto` and a
definite `min-height` has phase 2 in that minimum (pair B × D). G1 is first because it needs no other PR, and
because the limits without it would raise a box whose `auto` row stays 20 (specification for the rule; condition D
for the order).

The set is `max_fn == Auto`: `auto` and `minmax(x, auto)`; no other track, no collapsed one, and no row that the
rewrite of §4.1 made from a percentage (`min-height: 300px`, rows `10% 20px`: 20 and 20 stay until FB-2).
`stretch` is true for `align-content` (rows) and `justify-content` (columns) of `normal` or `stretch`, as
`ContentDistribution` already reads them. With `align-items: center` or `justify-items: center` the track
is stretched; the item keeps its
size and is centred. Columns: an item with `width: auto` reports the container's width as its max-content today
(row G of the intrinsic plan), so its `auto` column has no free space and G1 does not move it. A column of items
with stated widths moves (§5). FB-2 does not rely on G1: rows 34 to 37 and 47 of the baseline plan have fixed
rows.

### §4.4 The base size of a flexible track (decision 3)

§12.5 gives a flexible track with an `auto` minimum its base from the items in it, by two different numbers:

1. **Phase 1** (a max-content constraint): the max-content contribution (step 3.3, quoted in §3.1), for rows the
   height that `row_contributions` measures at the column's width. It does not read the item's minimum. G3.
2. **A definite space** (phase 2, a stated or assigned size, every column): the minimum contribution, for an item
   with `width: auto` "the outer size that would result from assuming the item’s used minimum size as its preferred
   size" (§12.5 step 2), with §6.6 for a minimum of `auto`. G4 builds it for every track with an `auto` minimum,
   on both axes: `minimum_contribution` (NEW, helpers.rs), and `minimum` becomes an `f32`.

**Why G4 waits.** `min-width` and `min-height` compute to 0 initially, so the grid cannot tell a stated 0 from
the initial value. Flex reads the computed value as it is (`minimum.is_auto()` in `collect_flex_items`) and the
grid does the same (invariant E; ECS design: one reading). With the initial 0, G4 would make pages worse than
they are after G3: B4 with a plain 200px item has a row of 200 then, right under `min-height: auto`, and would
have 60 (derived). Reading the initial 0 as `auto` in the grid alone would break `min-height: 0` on an item in a
`1fr` row of a stated height, which is right on main. **Rows share this prerequisite**: log page G9 has a definite
height.

**Until G4** the caller sets `minimum` only where the automatic minimum is 0 whatever `min-height` computes to
(§6.6), so a stated 0 and the initial 0 agree and L1 is not needed (PM 3094, PM 3100). The number is then the
minimum contribution of §12.5 step 2, **M**: the measured contribution if the preferred block size is a length.
Else, for `auto` and for a percentage ("behaves as auto or depends on the size of its containing block"), the outer
size at the used `min-height`: under `border-box` the minimum already holds padding and border. A percentage
`min-height` is 0 here (css-sizing-3 §5.2.1, step 4). A subgrid item is an item like any other here: its measured
box holds its edges once (§4.7).

| Item, in the row axis | `minimum` | Ground |
|---|---|---|
| A scroll container in one row, flexible or not; in every definite row space. Until G3 a flexible row reads it only where the grid is lower than its rows (`content` < S, the sum of phase 1, which is computed for this in a stated or assigned size too); else it takes the whole contribution, as main. S is not yet the size that the flex factors ask for, and an assigned size is often the S of the parent's measurement: for two rows `minmax(auto, 1fr)` with 20px and 50px S is 70, and shares of 35 would cut the second item. Under a stated `height: 70px` 35 and 35 is the specification's value; it comes with G3, which removes the condition. G2 | `Some(M)`, which steps 2 and 3 read as the base of a track with an `auto` minimum | §6.6, first condition. With §12.6 for rows (§4.1) the row then grows to its content where there is room, and stops at the limit where there is none: `max-height: 100px`, one `auto` row, 200px of content: row 100, and the item scrolls. Without it G2 would leave a row of 200 over what follows a grid of 100 |
| Crosses several rows of which one is flexible; in every row space, stated and assigned ones too. G3 | `Some(M)` | §6.6, third condition. In every space, because the parent's measurement and the final run must count the item in the same rows (pair D × F). A grid of a stated height moves with it, to the specification's value: `height: 300px`, rows `auto 1fr`, an item across both with 100px of content: 0 and 300, main 100 and 200. Where its rows end up lower than the content of the item, that content lies over what follows: exception (c) of §7 |
| Any other item in one flexible row; in phase 2 after phase 1, or in an assigned size without a `reference`. G3 | `Some` of the content size that phase 1 read | It is the minimum contribution under `min-height: auto`. It is too large under a stated minimum below the content (page "stated 0" of §5); main has a row of 0 there, so condition D holds |
| Any other item in one row, in a space that is definite for percentages (a stated size, an assigned size with a `reference`), or in a row that is not flexible. Every column | `None`: a plain flexible track has the base of its fixed minimum, 0 for `1fr`; a track with `written_minimum` and an `auto` track keep main's numbers | condition D: main is right here for `min-height: 0`, and G4 cannot tell that from the initial value. `1fr 1fr` columns of 100px with an 80px box stay 50 and 50; two `auto` rows of 80 in `height: 100px` stay 80 and 80 |

A plain item in an `auto` row under `max-height` keeps its row and stands out of the grid's box: the specification's
value under `min-height: auto`, and no case of condition D.

**A minimum of 0 that stays, before and after G4** (§6.6): a scroll container (overflow `hidden`, `scroll`,
`auto`; not `clip`); a track `minmax(0, 1fr)`; an item that crosses several tracks of which one is flexible.

**Removing `written_minimum` in G4** needs the measure first: under `Some(0.0)` a flexible track keeps its infinite
limit, so an `inline-grid` with one column `minmax(auto, 1fr)` and an 80px item would go from 80 to 300. The
max-content half of `compute_grid_intrinsic` must use the indefinite space (`None`) before; that is row 2 of the
intrinsic plan, and not a question of G4 (§7).

**S4 is the next grid PR after G4, not before S2** (PM 3122; the intrinsic plan's §8, "A track's base size is not
the min-content contribution"). Until S4 an item with `width: auto` reports about 1px as its min-content and the
container's width as its max-content. With true contributions before the grid reads the minimum, a stated
`min-width: 0` would be lost: the base would be the content. And with true contributions but the growth limit as
the size (R5), a base of 0 would still end at the content. So S4 takes §12.6 for columns with it; its question is
"how large are the column contributions of an item, and are they used as §12.6 says?". All values derived:

| Page | Main | After S2 | After G4 | After S4 | Specification |
|---|---|---|---|---|---|
| a 50px grid, one `auto` column, an item with `width: auto; min-width: 0` and 100px of content | 50 | 50 | 50 | 50 | 50 |
| the same without `min-width` | 50 | 50 | 50 | 100 | 100 once the initial value is `auto` |
| `1fr 1fr` in 100px, an item with an 80px word | 50, 50 | 50, 50 | 50, 50 | 80, 20 | 80, 20 |
| two `auto` columns in 300px, a 300px child in each | 300, 300 | 300, 300 | 300, 300 | 300, 300 | 300, 300 |
| `0fr 100px` in 300px, an item with an 80px word | 200, 100 | 0, 100 (from G1) | about 1, 100 | 80, 100 | 80, 100 |

With S4 before G4 the first page would be 100, and with S4 without §12.6 as well. G4 with contributions of about
1px makes no page worse than it is before S2: for an item with `width: auto` its base is the about 1px that main
has, and for an item with a stated width it is exact. So G4 and S4 stay two PRs.

**The seam to the intrinsic plan.** Its PR 4 lists "a track's base size is not the min-content contribution" and
§6.6. G4 takes over which number a track reads and the rule that makes the minimum contribution, and corrects that
text (its §3 rows for §12.5 and §6.6, the first constraint of its §8). The intrinsic plan's PR 4 keeps where the
min-content and max-content numbers come from (row G).

**The order for columns** (the PM arranges it with L1). Layouts are per flex item and level, before → after.

| Step | Owner | What | Needs | Layouts |
|---|---|---|---|---|
| S1 | Layout | Flex, horizontal main axis: `compute_automatic_minimum` reads the min-content of `content_sizes` in place of its layout at 1px. A part of the intrinsic plan's PR 5 that stands alone; slot draft in §8 | nothing: `content_sizes` and the measure entry (#1188) are on main | row item: 3 → 3 |
| S2 | L1 | `#11-min-size-initial-value-auto`: the initial value `auto`, for flex, grid and block in one PR | S1; G3; the max-content half of row 2 of the intrinsic plan | row item: 3 → 3 (3 → 4 without S1). Column item, content basis: 3 → 3; definite basis: 2 → 3; in a vertical writing mode one more (`#11-flex-automatic-minimum-measured-at-1px`) |
| S3 | Layout | G4, the next grid PR after S2. Right at once: rows (log page G9), and columns of items with a stated width (log page G2) | S2 | none |
| S4 | Layout | Row G of the intrinsic plan's PR 4, the next grid PR after G4: `column_contributions` asks `intrinsic_contribution`, as `compute_grid_intrinsic` does on main, in place of the two layouts of `measure_item_content`; §12.6 for columns (the slot of R5); `subgridded` in the column measurement (§4.2). Acceptance: `0fr 100px` with an 80px word is 80, 100 | G4 | grid item: 4 → 2 |

S1 → S2 → S3 → S4. The counts are derived from the layout calls of
the flex crate at 0cea50198 (helpers.rs lines 137/260, main_size.rs line 138, algo.rs lines 247/422) and the
measured 3 per level of the intrinsic plan's §9; S2's first commit measures them. Nested d deep a row stays at
3^d. A column item with a definite basis (`flex: 1` in a column of a definite height) goes from 2^d to 3^d: its
content height needs one layout, and no PR named here removes it. The flexible-lengths PR, the collapsed-items PR
and FB-5 change no measurement; the one measurement on a vertical main axis (`main_size::measured`) is on main.
PR 5 as a whole is not needed for S2; S1 is: the layout at 1px gives about 1px for a block item with
`width: auto`, so S2 alone would cost a layout per item and give no minimum.

### §4.5 The number of layouts (decision 4)

Measured on main: 4 layouts per item on log pages A3 and E1, 1 of them not a probe (two in
`measure_item_content`, one in `row_contributions`, one to place). No PR here adds one: phase 1, phase 2, the
limits between them and §12.8 are arithmetic over the contributions of one measurement, and `minimum` before G4
reads the item's style, span and measured box. With a subgrid item the loop of up to three passes does repeat
layouts (`measure_item_content` and `row_contributions` are inside it), as main; both phases run inside one pass.
Nested grids keep main's count per level and exponent (`#11-nested-flex-grid-items-laid-out-twice`).

### §4.6 Percentages (decision 5)

| | Stated height | `height: auto`, phase 1 | `height: auto`, phase 2 |
|---|---|---|---|
| Percentage row | against the content box, with the limits applied (G1) | `auto` (§7.2.1) | `auto` until FB-2, as main: both phases get the rewritten definitions while `block_available` is `None`. §12 step 3 resolves it against `content`; FB-2 keeps that (rows 48, 49 there; one question per PR) and only stops the rewrite for phase 2 |
| Percentage `row-gap` | against the content box | zero (Gaps §2.3) | against `content`. Without a limit that is main's value: fixed rows keep their sizes and the gutters stand out of the box. Under a limit or in an assigned used size: G2 (R4), so the gap page of row 48 there is right after G2, like row 47: the tracks must stand between the gutters they were sized with |
| `1fr` row | definite case, base 0 | indefinite case (G3) | definite case, base from `minimum` (§4.4) |

A child of an item with `height: 100%` (log page B7) has the area of the stretched item as its reference in the
final layout, where `area_input` passes the block size of the area. In `row_contributions` the block size is
`None`, so the percentage is `auto` and adds nothing to the row. The result of phase 1 is **known and not
stated**: the grid uses it for free space, gaps and alignment (§12 step 3; Gaps §2.3; §11.5), and no percentage of
an item resolves against it. A height that flex sets is **definite** for `fr` rows (elidex decides; the
specification is silent): it arrives as `Some` through `assigned_block.reference_or_else`, and FB-2 passes the
known height there after FB-3.

### §4.7 Touched or not (decision 6), and the used height (decision 7)

| | Touched? |
|---|---|
| Subgrid | Yes. G0 removes `add_subgrid_axis_mbp`: the contribution of a subgrid item is already its margin box (`row_contributions`, `column_contributions`), so the helper counted the edges twice, and it indexed the list of contributions, one entry per item, by the item's first track. Left alone, G3 would carry the wrong numbers into flexible rows, which read no contribution on main. G2: `subgridded` (§4.2). `SubgridContext.row_gap` reads the gap of phase 2 |
| `auto-fit` collapse | Yes, G0: the flags are an input, a collapsed track is a fixed 0, and sizing no longer counts the gutters beside it. The number of repetitions is not touched |
| Fragmentation | No. `compute_grid_fragmentation` reads the new row sizes; G2 applies the limits before the box is cut to `consumed_block_size`. Resumed rows: `#11-resumed-flex-grid-table-one-row-per-fragment` |
| Absolutely positioned children | No. `resolve_grid_abspos_cb` reads the new tracks and the new box |
| Baselines | No. `position_items` reads the new row positions. The shims of §12.5 step 1 are not built on main or here (`#11-grid-track-sizing-ignores-baseline-shims`); the grid half of `#11-flex-grid-baseline-fallback-reads-stored-box` stays |
| "A grid reads the used height" (PM 3031) | Yes, G2: an assigned used height is the space of phase 2, with a `reference` or without (§4.1). The grid's own limits apply only where no height was assigned |

## §5. The difference, page by page

Viewport 1200 × 768. "After": the PR that makes the page right; of two, the first gives the value in brackets.
Every page was derived after each of G1, G2 and G3; a PR that is not named leaves the page at the value before it.

| Log pages | Main, measured | Specification | After |
|---|---|---|---|
| A1 to A8b, A10 to A13 (14 pages): flexible rows, `height: auto` | flexible rows 0; A3: grid h 50 | A3: rows 20, 100, 30, grid h 150 | G3 |
| A14, four contexts of A3 (flex item, float, `inline-grid`, grid item) | as A3 | as A3 | G3 |
| B5: A3 with `min-height: 100px` | grid h 50 | 150 | G2 (grid h 100, `1fr` row 50), G3 |
| B4-20-1fr-20, B4-1fr: `max-height: 100px`, a 200px item in the `1fr` row | row 0; grid h 40, 0 | row 200, grid h 100 | G3 |
| B1-max: one 20px item, `max-height: 10px` | grid h 20 | grid h 10, item 20 | G2 |
| B3-20-1fr-20, B3-auto-1fr-auto, B6-20-1fr, B7: `min-height: 300px` with a `1fr` row | grid h 40, 50, 20, 40; `1fr` row 0 | grid h 300; `1fr` row 260, 250, 250, 260; B6: gap 30; B7: the child with `height: 100%` is 260 | G2 |
| B3-center, B3-end, B3-space-between: rows `20px 20px`, `min-height: 300px` | grid h 40; rows at y 0, 20 | grid h 300; rows at y 130, 150; 260, 280; 0, 280 | G2 |
| B1-min, B1-border-box, B1-vh, B1-percent, B2-inline-grid, B2-float: one `auto` row, a minimum height | grid h 20 (40 with padding); item h 20 | grid and item as high as the minimum | G2 |
| B3-two-auto, B6-two-auto: two `auto` rows, `min-height: 300px` | grid h 70; rows 20, 50 | grid h 300; rows 135, 165; B6: gap 30, rows 120, 150 | G2 |
| B2-abspos, B2-flex-item, B2-grid-item: the parent applies the minimum | grid h 300, item h 20 | item h 300 | G1 where the assigned height has a `reference`, else G2 (B2-abspos) |
| D-auto-h100: `vertical-rl`, rows `auto 1fr auto`, `height: 100px` | grid w 50, `1fr` row w 0 | grid w 150, row w 100 | G3 |
| D-min-width-h100: the same with `min-width: 300px` | grid w 50 | grid w 300, row w 250 | G2 |
| D-auto, D-min-width: the same with `height: auto` | grid 50 × 1200 | grid 150 × 40, 300 × 40 | width: G3, G2. Height: not here (below) |
| G2: `1fr 1fr` columns, 100px; an item with `width: 80px` | 50, 50 | 80, 20 | G4 |
| G9: `1fr 1fr` rows, `height: 100px`; contents 80 and 10 | 50, 50 | 80, 20 | G4 |
| G1, G3-word, G7-1fr-2fr, G7-repeat: flexible columns, items with `width: auto` | G1: 50, 50 | G1: 80, 20 | G4 and S4 |
| C-float-\*, C-abspos-\* (6 pages): flexible columns in a shrink-to-fit grid | C-float-1fr-1fr: grid w 50 | 100 | not here: row 2 of the intrinsic plan |
| C-inline-grid-\* (5 pages) | grid w 300 | 50 to 100 | not here: row 2 of the intrinsic plan, as above (§10). Controls of G3 at 300 (step 5 of §4.1) |

Right on main, and controls in every PR: the other 17 log pages (A9, B1-percent-auto, C-control-300, the `1fr` and
`minmax0` pages of C-float and C-abspos, E1 to E3, G3-two-words, G4, both G5, both G6, G8). The height 1200 of
D-auto and D-min-width is the inline size of a vertical grid, which falls back to the containing block's width in
`layout_grid`: rows 3 and 4 of the intrinsic plan (its §10.2 D9 asks for this measurement).

**Pages from the reviews, all derived; the commit before G0 that adds the page module measures them at main's
values.** Grids are `width: 300px; height: auto` unless the page says more; "B4" is B4-20-1fr-20.

| Page | Main (derived) | Specification (derived) | After |
|---|---|---|---|
| `grid-template-columns: repeat(auto-fit, minmax(100px, 1fr))`, one item | column 100 | 300 | G0 |
| `grid-template-rows: minmax(50%, 1fr)`, a 40px item | row 0, grid h 0 | row 40, grid h 40 | G3 (the minimum is a fixed 0 until G4) |
| rows `minmax(10%, 50px)`, 80px of content | row 50 | 50 | control of every PR |
| `display: inline-grid`, columns `minmax(50%, 1fr) minmax(50%, 1fr)`, items 80px and 10px wide | columns 150, 150 | the same | control of every PR |
| `display: inline-grid` in 100px, the column `minmax(100px, 50%)`, an item `width: 200px` | grid w 100 | 100 | control of every PR |
| rows `auto auto`, the only item a subgrid on rows in row 1, `padding: 5px 0`, a 20px child; the same with the subgrid first in the document at `grid-row: 2`, then a 10px item at `grid-row: 1` | row 1 is 40; rows 20, 30 (measured, §1) | 30; rows 10, 30 | G0, in the layout (§1) |
| `height: 300px; max-height: 100px`, one `auto` row, a 20px item | grid h 300, row 20 | grid h 100, row 100 | G1 |
| `grid-template-columns: auto auto`, one absolutely positioned child | columns 150, 150 | 150, 150 (§12.8) | control |
| `min-height: 300px; grid-template-rows: minmax(10px, 100px) 1fr`, no item | rows 100, 0; grid h 100 | rows 100, 200; grid h 300 | G2 |
| `min-height: 300px`, rows `10% 20px`, two 20px items | rows 20, 20; grid h 40 | rows 30, 20; grid h 300 | G2 (grid h 300). The rows: FB-2 |
| `max-height: 100px`, one `auto` row, the item `overflow: auto` with 200px of content, a block after the grid | row 200, grid h 200 | row 100, grid h 100; the item scrolls, the block is clear | G2 |
| the same, the item not a scroll container | row 200, grid h 200 | row 200, grid h 100 | G2 |
| `height: 50px`, the row `minmax(10px, 100px)` | row 100 | row 50 | G2 |
| `height: 100px`, two `auto` rows, each with 80px of content | rows 80, 80 | the same | control of every PR |
| `height: 300px`, rows `minmax(auto, 0fr) 100px`, a 40px item in row 1 | rows 40, 100 | the same | control of G1 |
| `width: 300px`, columns `auto auto`, item 1 a subgrid on columns with `width: 80px`, item 2 `width: 50px` | columns 80, 50 | by the subgrid's content, not its width | G1 (165, 135). The stated width: S4 |
| an `auto` row holding a `vertical-rl` subgrid on columns, `height: 50px`, 20px of content | row 50 | row 20 | G2 |
| `max-height: 60px`, rows `auto 1fr 20px`, A `grid-row: 1 / 3; height: 100px`, B in row 3 | B at y 100, grid h 120 | B at y 100, grid h 60 | B: control in every PR. Grid: G2 |
| `max-height: 20px`, rows `minmax(min-content, 1fr)`, a 40px item | row 40, grid h 40 | row 40, grid h 20 | row: control. Grid: G2 |
| a row with `align-items: flex-start` holding a grid, `min-height: 300px`, 20px of content | grid h 20, row 20 | grid h 300, row 300 | G2 |
| a column flex container, `height: auto`, holding a grid (`flex-grow: 1; min-height: 300px`, 40px of content) and a block (`flex-grow: 1`, 20px) | container h 580, grid 430, block 150; after the flexible-lengths PR 580, 300, 280 | 580, 300, 280 | control of G2 at the values of that day. With the grid's minimum in its flex base size it would be 320, 300, 20 |
| an `auto` row holding a subgrid on rows, `min-height: 100px`, 20px of content | row 20 | row 20 | control of G2 |
| the same, the subgrid with `height: 50px` | row 50 | row 20 | G2 |
| `width: 300px`, columns `auto auto`, item 1 a `vertical-rl` subgrid on rows with `width: 80px` and 20px of content, item 2 `width: 50px` | columns 165, 135 after G1 (derived) | 135, 165 | G2 (measured) |
| `max-height: 100px`, one `auto` row, a scroll container with 200px of content and `height: 200px`; `height: 100%`; `min-height: 150px; padding: 10px`; the same under `border-box` | row 200, 200, 220, 220 (derived) | 200, 100, 170, 150; grid h 100 | G2 (measured) |
| rows `minmax(auto, 1fr) minmax(auto, 1fr)`, two items `overflow: hidden` with 20px and 50px of content | rows 20, 50; grid h 70 | rows 50, 50; grid h 100 | G3 (G2 as main, measured) |
| the same grid as a stretched grid item | rows 20, 50; grid h 70 | rows 50, 50; grid h 100 | G3 (G2 as main, measured) |
| the same with `max-height: 40px` | rows 20, 50; grid h 70 | rows 20, 20; grid h 40 | G2 (measured) |
| the same with `min-height: 300px` | rows 20, 50; grid h 70 | rows 150, 150; grid h 300 | G2 (measured) |
| the same with `height: 70px` | rows 20, 50 (derived) | rows 35, 35; grid h 70 | G3 |
| rows `minmax(auto, 0fr)`, a 40px item with `overflow: hidden` | row 40, grid h 40 | row 0, grid h 40 (§12.7: 0 times the fraction, the base is 0) | G3 (G2 as main, measured); exception (a) of §7 |
| `max-height: 100px`, rows of two scroll containers with 200px of content and a plain 20px item | rows 200, 200, 20 (derived) | 40, 40, 20; grid h 100 | G2 (measured) |
| a grid with `grid-template-rows: subgrid` and no parent grid, `min-height: 100px`, a 20px item | grid h 20 | grid h 100 | G2 |
| `min-height: 300px`, rows `0fr 20px`, a 40px item in row 1 | rows 0, 20; grid h 20 | rows 40, 20; grid h 300 | G2 (grid h 300, rows 0, 20 as main), G3 |
| B4, the middle item `overflow: auto` | row 0, grid h 40 | row 60, grid h 100; the item scrolls | G3 |
| the same with `height: 200px`; with `padding: 40px` and no height; with `height: 100%` | row 0, grid h 40 | row 200; 80; 60; grid h 100 | G3 |
| "stated 0": B4, the middle item `min-height: 0` | row 0, grid h 40 | row 60, grid h 100 | G3 (row 200, grid h 100), G4 |
| `grid-template-columns: 0fr 100px`, an item with an 80px word and `width: auto` | columns 200, 100 | 80, 100 | G1 (0, 100), G4 (about 1, 100), S4; exception (b) |
| `grid-template-rows: minmax(0, 0.5fr)`, a 40px item | row 0, grid h 0 | row 10, grid h 20 | G3 |
| A11a with `row-gap: 10px` | rows 0, 0; grid h 10 | rows 35, 35; grid h 80 | G3 |
| rows `1fr 1fr`, A in row 1 20px high, B across both 100px high; and with B first in the document | rows 0, 0 | rows 50, 50; grid h 100 in both orders | G3 |
| rows `minmax(min-content, 1fr) 1fr`, a 100px item across both | rows 100, 0; grid h 100 | rows 100, 0; grid h 100 | control |
| a column flex container holding a grid (rows `auto 1fr auto`, two 100px columns; A `grid-row: 1 / 3`, B `grid-row: 2 / 4`, each 100 high) and a block | rows 100, 0, 100; grid h 200; block y 200 | rows 0, 100, 0; grid h 100; block y 100 | G3 |
| `height: 300px`, rows `auto 1fr`, A across both with 100px of content, C in row 2 | rows 100, 200; C at y 100 | rows 0, 300; C at y 0 | G3 |
| `height: 300px`, rows `auto 0.5fr`, A across both with 100px of content, C in row 2 | rows 100, 100 | rows 150, 150 | G1 (200, 100), G3 |
| `height: 300px`, rows `auto 0fr`, a 40px item across both | rows 40, 260 | rows 300, 0 | G1 |
| rows `auto 0fr`, a 40px item across both | rows 40, 0; grid h 40 | the same | control |
| `width: 100px`, columns `minmax(auto, 1fr) minmax(auto, 1fr)`, an item `width: 80px` | 80, 20 | 80, 20 | control |
| `display: inline-grid`, one column `minmax(auto, 1fr)`, an item `width: 80px` | grid w 80 | 80 | control, also of G4 (§4.4) |
| `width: 100px; grid-template-columns: auto 1fr auto`, item A `grid-column: span 2; width: 200px`, item B `width: 10px` | columns 200, 0, 10; B at x 200 | columns 0, 200, 10; B at x 200 | control: B at x 200 in every PR; the columns in G4 |
| `grid-template-rows: 0fr`, a 40px item | row 0, grid h 0 | row 40, grid h 40 | G3 |
| rows `0.5fr`, a 40px item with `overflow: auto` | row 0, grid h 0 | grid h 40, row 20 | G3 |
| rows `0fr`, a 40px item with `overflow: hidden` | row 0, grid h 0 | grid h 40 around a row of 0 | G3; exception (a) of §7 |
| rows `minmax(0, 0fr)`, the same item: how an author gets no space | row 0, grid h 0 | row 0, grid h 0 | control |
| `grid-template-columns: 0fr 100px`, the first column empty | columns 200, 100 | 0, 100 | G1 |
| the same, an item `width: 10px` in the first column | columns 200, 100 | 10, 100 | G1 (0, 100: the item overflows its column), G4; exception (b) |
| `height: 300px`, rows `0fr 100px`, a 40px item in row 1 and an item in row 2 | rows 200, 100 | 40, 100 | G1 (0, 100: the second item lies over the first), G4; exception (b) |
| the same rows with `height: auto` | rows 0, 100 | 40, 100 | G3 |
| the same grid as a stretched grid item | rows 0, 100; grid h 100 | 40, 100; grid h 140 | G3 (grid h 140, rows 0, 100: the assigned height is definite), G4; exception (b) |
| `max-height: 60px`, rows `auto 1fr 20px`, A `grid-row: 1 / 3` with 100px of content, B in row 3 | rows 100, 0, 20; B at y 100; grid h 120 | rows 0, 40, 20; B at y 40, under the content of A; grid h 60 | G3; exception (c) |
| `height: 100px`, the same rows, A with 200px of content | rows 200, 0, 20; B at y 200 | rows 0, 80, 20; B at y 80, under the content of A | G3; exception (c) |
| the same with `min-height: 100px` in place of `height` | rows 200, 0, 20; B at y 200; grid h 220 | rows 0, 200, 20; B at y 200, clear of A (only because no other flexible row, factor below 1 or percentage gap takes the space); grid h 220 | control: B |
| the same with `height: 300px` | rows 200, 80, 20; B at y 280 | rows 0, 280, 20; B at y 280, clear of A for the same reason | control: B |
| `height: 300px`, rows `auto 1fr 1fr`, A `grid-row: 1 / 3` with 200px of content, C 10px in row 3 | rows 200, 50, 50 | rows 0, 150, 150; C at y 150, under the content of A | G3; exception (c) |
| the same with the first row `min-content` | rows 200, 50, 50 | rows 0, 150, 150: step 4 gives space to flexible tracks only | G3; exception (c) |
| the same rows `auto 1fr 1fr` with `max-height: 300px` | rows 200, 0, 0 | rows 0, 150, 150 | G3; exception (c) |
| rows `auto 0.5fr 1fr`, A with 120px of content, C in row 3 | rows 120, 0, 0 | rows 0, 80, 160 | G3; exception (c) |
| `row-gap: 10%`, rows `auto 1fr 20px 20px`, A with 200px of content, C in row 3 | C at y 248 | C at y 176 | G3; exception (c) |
| rows `min-content 0.5fr 20px`, A with 200px of content, C in row 3 | C at y 200 | C at y 100 | G3; exception (c) |
| `height: 50px`, rows `minmax(auto, 1fr) 20px`, A across both with 100px of content | rows 80, 20 | rows 30, 20 | G3; exception (c) |
| `height: 300px`, rows `auto 1fr 1fr`, A with 200px of content and `min-height: 200px` | rows 200, 50, 50 | rows 0, 200, 100; C at y 200, clear of A | control: C |
| `height: 300px`, rows `auto minmax(min-content, 1fr) 1fr`, A with 200px of content | rows 0, 200, 100 | rows 0, 200, 100; C at y 200, clear of A | control: C |
| rows `0.5fr` as a stretched grid item, 40px of content | row 0; grid h 0 | row 40; grid h 40 | G3 (row 20; grid h 40), G4; exception (b) |
| rows `0.25fr 0.25fr` as a stretched grid item, 40px and 20px of content | rows 0, 0; grid h 0 | rows 40, 20; grid h 60 | G3 (rows 15, 15; grid h 60), G4; exception (b) |
| rows `auto 1fr 1e38fr`, items 20px and 100px | rows 20, 0, 0 | rows 20, 100 and a finite third one | G3 |
| `width: 100px`, columns `minmax(80px, 0.5fr) 0.5fr`, 20px of content in the second; the same as rows in `height: 100px` | 80, 20 | 80, 20 | control of every PR |
| the same two grids, the second track empty | 80, 20 | 80, 10 (§12.7.1 step 2) | G4 |
| rows `0.5fr 0.5fr`, 80px and 10px of content | rows 0, 0; grid h 0 | rows 80, 20; grid h 120 | G3 (rows 80, 40; grid h 120), G4 |
| `grid-template-columns: 0fr 1fr`, an item `width: 10px` in each | columns 300, 0 | 10, 290 | G1 (0, 300), G4; exception (b) |
| `display: inline-grid`, the column `minmax(0, 0fr)`, an item `width: 80px` | grid w 0 | 0 | control of G1 |
| rows `minmax(auto, 50px)`, an 80px item | row 80 | row 50, grid h 50 | G4 |
| rows `fit-content(20px)`, a 40px item with `overflow: auto` | row 40 | row 20, grid h 20 | G2 |
| rows `minmax(auto, 50px)`, an 80px item with `overflow: auto` | row 80, grid h 80 | row 50, grid h 50 | G2 |
| rows `minmax(auto, 50px) auto`, two items with `overflow: auto`, 80px and 100px of content | rows 80, 100; grid h 180 | rows 50, 100; grid h 150 | G2 |
| rows `minmax(auto, 50%)`, a 40px item with `overflow: auto` | row 40, grid h 40 | row 20, grid h 40 | control of G2. The row: FB-2 |
| `min-height: 300px; grid-auto-rows: minmax(auto, 1fr)`, items 20px and 50px high | rows 20, 50; grid h 70 | rows 150, 150; grid h 300 | G2 |
| `max-height: 100px; align-content: center`, two items 80px high; the same with `safe center` | rows 80, 80 at y 0, 80; grid h 160 | rows 80, 80; grid h 100; at y -30, 50; at y 0, 80 | G2 |

The `minmax(0, 0fr)` page: the minimum is fixed, so step 4 leaves the track; in §12.7 the item gives a fraction of
40 and the row is 0 times that. `min-height: 0` on the item alone does not help: under the max-content constraint
of phase 1 step 3.1 does not read the item's minimum.

**Pages for G1.** All derived; the test pages then gave the same values before and after G1, but for the three with
`start` (below) and the centring page, measured after G1 alone. Rows: `width: 300px`, items with a 20px and a 50px
high child. Columns:
`width: 300px; grid-template-columns: auto auto`, items `width: 20px; height: 10px` and `width: 50px; height: 10px`.

| Page | Main | Specification | After |
|---|---|---|---|
| `display: grid; align-items: center; justify-items: center; min-height: 100vh`, one item `width: 100px; height: 20px` | grid h 20; item at x 0, y 0 | grid h 768; row 768; item 100 × 20 at x 550, y 374 | G1 (x 550, y 0, grid h 20), G2 |
| `height: 300px`, one `auto` row | row 20, item h 20 | row 300, item h 300 | G1 |
| `height: 300px`, two `auto` rows | rows 20, 50 at y 0, 20 | rows 135, 165 at y 0, 135 | G1 |
| the same, `align-content: center` | rows 20, 50 at y 115, 135 | the same | control |
| the same, `align-content: start` | rows 20, 50 at y 0, 20 | the same | control |
| columns, `justify-content: normal` | columns 20, 50; items at x 0, 20 | columns 135, 165; items 20 and 50 wide at x 0, 135 | G1 |
| columns, `justify-content: stretch` | as `normal` | as `normal` | G1 |
| columns, `justify-content: start` | columns 20, 50 | the same | control |
| `grid-template-columns: auto auto`, no item, `justify-content: start` | columns 150, 150 | 0, 0: step 5 of §12.5 and no stretching | G1 (§4.1, step 5) |
| columns; item 1 a subgrid on columns with `width: 80px; padding: 0 5px`, item 2 `width: 50px` | columns 90, 50 | by the subgrid's content, not its width | G1 (170, 130). The stated width: S4 |
| the page of the column flex container above (`flex-grow: 1; min-height: 300px`): the item in the grid | item h 40 in a grid of 300 | item h 300 | G1 |
| the `vertical-rl` subgrid on columns with `height: 50px` above: its width in the one `auto` column | subgrid w 10 | subgrid w 300 | G1. Its height: G2 |

The parser drops `start` for `justify-content` and `align-content`, so the value stays `normal`, which G1
stretches: the three pages with `start` need `#11-content-alignment-start-end-keywords-dropped` (L1). Without it G1
would make the two controls worse than main, so that slot lands before G1. The parser drops `end` too: without the
slot B3-end has the rows of `normal` after G2 (y 0, 20; measured).

## §6. Tests

| What | Where and how |
|---|---|
| Pages | The measurement file becomes the test module `grid_block_size` of elidex-layout, beside crates/layout/elidex-layout/src/layout/tests/column_flex_cross.rs, whose `Page` it uses. A commit before G0 has every page of §5 at main's measured value; each PR changes the values of its pages and no others, and a page not right yet names the PR or slot that repairs it. The G1 pages are a module of their own, so no test file passes 1000 lines |
| Expected values checked by hand for this plan | A3, A5, A6, A7, A10, A11a, A11b, A13, B3-20-1fr-20, B3-auto-1fr-auto, B3-two-auto, B3-center, B4-20-1fr-20, B6-two-auto, B6-20-1fr, D-min-width, G7-1fr-2fr, G7-repeat. The others were not checked |
| Track arithmetic | Unit tests in tests/expand.rs (NEW): the five pages of the slot's table; flex factors below 1 with and without a base; an item across `20px 1fr` and across `auto 1fr`; phase 2 in the size of phase 1 with a minimum, with a maximum and with no limit; `minimum` of `Some(0)`, of `Some` of the content and of `None`; `minmax(10px, 100px) 1fr` in 300; the crossed gutters in step 4 and in `fr_size`; step 4 with factors that sum to 0.5 and with `0fr 0fr`; `written_minimum` in a definite space; `0fr`; a percentage inside `minmax()`; step 5 with `Some(0.0)` and with no contributions; a percentage gap with and without a binding limit; the set of §12.8; a collapsed track beside a flexible implicit track |
| The depth limit | A unit test of the arm: `min-height` with `height: auto`, and a vertical grid's width |
| Counts | Log pages A3 and E1: 4 layouts per item, 1 not a probe, asserted in every PR. A grid in a grid in a grid: the count of the innermost item, pinned at main's value before G0 |
| Supported surface | The tests above are the engine-independent coverage. elidex-wpt has no css-grid suite (§10) |

## §7. Pull requests

| PR | Its question | Files | Production / tests, lines (estimate) | Gate |
|---|---|---|---|---|
| split | No behaviour: the fragmentation functions of lib.rs move to fragment.rs (NEW) (§4.1) | lib.rs, fragment.rs | 0 / 0 | the PM reads the diff |
| **G0** | Which track list and which contributions does the sizing get? `TrackInput`, expand.rs, collapse before sizing as an input, `add_subgrid_axis_mbp` removed | track.rs, expand.rs (NEW), lib.rs, helpers.rs; tests | 120 / 200 | the PM reads the diff |
| **G1** | Which tracks take the free space of a definite size? §12.8 after §12.7 on both axes, `min_fn` / `max_fn`, flexible by `max_fn` (`0fr`), `written_minimum`, the skip of step 5 removed; `definite_content_size` in place of `resolve_explicit_height` | expand.rs, track.rs, lib.rs; tests | 90 / 240 | the PM reads the diff |
| **G2** | Which height limits the grid, and where do the tracks stand in it? The limits between the phases for both writing modes, phase 2 in that size for every grid, §12.6 for rows, the minimum contribution of a scroll container and its limited contribution in phase 1, an assigned used size as its space, `align-content`, the percentage `row-gap`, `subgridded`; the text of the intrinsic plan (row 5 in its §1, §3, §4, §6.1 and §8; in row 2, that the unbounded limit also holds for a flexible track with items) and the comment in lib.rs that names that slot for vertical widths. Closes `#11-grid-container-min-max-height-not-applied` | lib.rs, helpers.rs, expand.rs, track.rs; block/sizing.rs and lib.rs of elidex-layout-block; the intrinsic plan; tests | 160 / 320 | the PM reads the diff |
| **G3** | How high is a flexible row when the height is not known? Phase 1 (§12.5 step 4 under a constraint, the indefinite case of §12.7), `minimum: Some` in phase 2 and for an item across a flexible row, `fr_size`; `flexible_minimum`, the condition of G2 on scroll containers in flexible rows, goes (§4.4). Closes `#11-grid-flexible-rows-in-indefinite-height` | track.rs, expand.rs, lib.rs, helpers.rs; tests | 200 / 360 | the one code gate: the two phases and the flexible rows come together here |
| **G4** | Which minimum does a track take from its items? `minimum_contribution`, `minimum` as an `f32`, `written_minimum` removed, §12.5 steps 2 to 4 in a definite space, the limited contributions of step 2 for the items that G2 leaves, and the clamps of §6.6, in both phases; the text of the intrinsic plan (§4.4). Closes `#11-grid-track-ignores-minimum-contribution`. A percentage inside `minmax()` for rows. Acceptance includes the pages of exception (b) with a stated size: columns 10, rows 40, and `0fr 1fr` 10 and 290. Step 2 of §12.7.1 in every restart, also in a definite space, with this pair in both axes: `minmax(80px, 0.5fr) 0.5fr` in 100px stays 80, 20 with 20px of content in the second track and becomes 80, 10 with an empty one. Its text says: a column whose item has `width: auto` stays at about 1px until the next PR, S4 | helpers.rs, track.rs; the intrinsic plan; tests | 150 / 300 | the PM reads the diff |

**Order.** The three PRs of the header, the split, then G0 → two landings of L1 → G1 → G2 → G3, then S1 and the
max-content half of
row 2 of the intrinsic plan (L1 waits for these two and for G3), then FB-1. The two landings that G1 waits for are
`#11-content-alignment-start-end-keywords-dropped` and the `place-content` part of
`#11-place-alignment-shorthands-missing`: a dropped `start` in either leaves `normal`, which G1 stretches (§5);
`place-items` and `place-self` do not hold G1 up. The PRs of the multicol plan change
other crates and may land beside them. G1 before G2 and G2 before G3 by pair B × D. **G4 is the next grid PR
after S2 (L1) lands, and S4 the next after G4, with no other grid PR between** (PM 3114, PM 3122; §4.4). The
max-content half of row 2 is one call with `None` after G3, and the intrinsic plan decides whether it is cut out
as a PR of its own. It is not done inside G4: that would give G4 a second question, which space the measure uses,
and move the C pages in the same PR as the minimum (one question per PR).

**Condition D, checked against the pages of §5 and by reading.** Exactly three kinds of exception are accepted:

| Kind | Values, and the ground |
|---|---|
| (a) The closed `0fr` panel (PM 3109) | A `0fr` row with a scroll container has a grid of 40 around a row of 0 after G3, where main has a grid of 0; `0.5fr` gives a grid of 40 and a row of 20. The specification's value (§12.5 step 3.1: "use the items’ limited min-content contributions in place of their minimum contributions"). §8 has the slot |
| (b) A `0fr` track with content in a definite space is 0 from G1 until G4, columns and rows (PM 3114); a column whose item has `width: auto` until S4 (PM 3122) | The three pages of §5 marked (b), with main / between / specification and the overlap; G1's text carries them. No branch for `0fr` (PM 3100). Where the height is `auto` main has 0 already, and G3 gives the content. In a grid that its parent stretches, the assigned height is a definite space: from G3 the height is right and a `0fr` row is 0, and a row with a factor below 1 is lower than its content, until G4. None of these is worse than main, which has those rows at 0 |
| (c) A plain item across several rows of which one is flexible, with any other kind of row beside it, does not hold its rows open (PM 3222, PM 3229) | The specified value (§6.6, third condition: the automatic minimum size is 0). Its content lies over what follows whenever those rows end up lower than the content: in a height below the content, and also in a grid whose height has room for the content, or is `auto`, where another flexible row, a factor below 1 or a percentage gap takes the space. Main has an `auto`, `min-content` or `minmax(auto, 1fr)` row as high as the content needs. This is the final value: no later PR moves it, unlike (b). An author gets the content clear with `min-height` of that size on the item, where the minimum of the flexible row is `auto`, or with `minmax(min-content, 1fr)` for the flexible row. `min-content` for another row does not help: step 4 gives space to flexible tracks only. The pages are in §5 |

| PR | Moves only | Its text names |
|---|---|---|
| G0 | an `auto-fit` list with a flexible track in it or beside it; the tracks under a subgrid item with edges | nothing |
| G1 | `auto` tracks with free space in a definite size under `normal` or `stretch`; `0fr` tracks in a definite size; empty grids under other values; a stated height beyond its limits. Not a row that was a percentage | exception (b); `auto 0.5fr` in `height: 300px`: 200 and 100 until G3 (main 100 and 100, specification 150 and 150) |
| G2 | grids whose own limit on the block axis binds, grids with an assigned height that has no `reference`, a stated size or a limit on a subgridded axis, rows in a definite space whose growth limits do not fit, a scroll container in a row | a plain item under `max-height` stands out of the box (§4.4); under `center` and `end` such rows also stand out at the start of the grid, the specified default (css-align-3 §4.4.1) |
| G3 | grids with a flexible row in an indefinite block space, an item that crosses a flexible row in any space | exceptions (a) and (c) |

## §8. Slots

- `#11-grid-flexible-rows-in-indefinite-height`: G3 closes it. Its sentence on columns ("The missing minimum
  also holds for columns") moves to the first new slot below. Stretching `auto` tracks has no slot: G1 (PM 3086).
- `#11-grid-container-min-max-height-not-applied`: G2 closes it. To append to
  `#11-intrinsic-contribution-producer`: "Row 5 is closed by G2 of docs/plans/2026-12-grid-block-size.md."
- `#11-min-size-initial-value-auto`, text that replaces its trigger: "Trigger: these are on main: S1
  (`#11-flex-automatic-minimum-from-content-sizes`), G3 of docs/plans/2026-12-grid-block-size.md, and the
  max-content half of row 2 of docs/plans/2026-12-intrinsic-contribution-producer.md. Not the whole PR 5 of that
  plan, and not row G of it: row G (S4 of the grid plan) lands after G4. G4 of the grid plan is the next grid PR
  after this slot, S4 the next after G4. Layout counts: §4.4 of the grid plan."
- One sentence for docs/plans/2026-12-intrinsic-contribution-producer.md, at its row 2: "The max-content half of
  `compute_grid_intrinsic` (one call of `resolve_tracks` with an indefinite space, possible after G3 of
  docs/plans/2026-12-grid-block-size.md) lands before `#11-min-size-initial-value-auto`, because G4 of that plan
  follows L1's change directly and removes `written_minimum`. Row G (S4 there) is the next grid PR after G4, not
  before L1's change, and takes §12.6 for columns (`#11-grid-maximize-tracks-takes-the-growth-limit`) with it: with
  true contributions and no minimum contribution, a stated `min-width: 0` would be lost."
- Why each new slot is left and not done here: the first waits for L1 (§4.4); the second needs the
  true column contributions and is repaired with them in S4; the third needs what the intrinsic plan's PR 4 makes; the fourth is flex code that the intrinsic plan's PR 5 owns;
  the fifth is an observation and changes no code.

> **New: `#11-grid-track-ignores-minimum-contribution`** — Owner Layout, Re-eval-date 2027-01-31. **Defect** (CSS
> Grid 2 §12.5, §6.6). In a definite space a track with an `auto` minimum takes a base that is not the minimum
> contribution of its items: a flexible track takes none, an `auto` track takes the min-content contribution.
> `initialize_track` and `resolve_intrinsic_sizes` in crates/layout/elidex-layout-grid/src/track.rs.
>
> | Page | Specification | Main, measured at 0cea50198 |
> |---|---|---|
> | `grid-template-columns: 1fr 1fr; width: 100px`, an item with `width: 80px` | 80, 20 | 50, 50 |
> | the same, the item `width: auto` with an 80px child | 80, 20 | 50, 50 |
> | `grid-template-rows: 1fr 1fr; height: 100px`, contents 80 and 10 | 80, 20 | 50, 50 |
> | `grid-template-columns: 0fr 100px; width: 300px`, an item `width: 10px` in the first | 10, 100 | 200, 100 (derived; 0, 100 after G1) |
> | `grid-template-rows: 0fr 100px; height: 300px`, a 40px item in the first | 40, 100 | 200, 100 (derived; 0, 100 after G1) |
> | two `auto` rows, `height: 100px`, items with `min-height: 0` and 80px of content | 50, 50 | 80, 80 (derived) |
>
> Trigger: `#11-min-size-initial-value-auto` is closed; then G4 of docs/plans/2026-12-grid-block-size.md. The
> second page also needs row G of docs/plans/2026-12-intrinsic-contribution-producer.md.

> **New: `#11-grid-maximize-tracks-takes-the-growth-limit`** — Owner Layout, Re-eval-date 2027-01-31. **Defect**
> (CSS Grid 2 §12.6: "distribute it equally to the base sizes of all tracks, freezing tracks as they reach their
> growth limits"), for columns; G2 of docs/plans/2026-12-grid-block-size.md repairs rows. `effective_non_fr_size`
> in crates/layout/elidex-layout-grid/src/track.rs gives a track its growth limit whenever that is finite, and
> `maximize_tracks` hands the space out in order, not in equal parts. Page, derived:
> `grid-template-columns: auto auto; width: 300px` with two items of `width: auto`: 300 and 300. Not repaired with
> the rows: an item with `width: auto` reports 1px as its min-content, so equal shares would go below the content
> of columns that are right on main (two columns with a 300px child each).
> Trigger: S4 of docs/plans/2026-12-grid-block-size.md (row G of the intrinsic plan), which replaces that 1px and
> repairs this in the same PR.

> **New: `#11-grid-sizing-not-re-resolved`** — Owner Layout, Re-eval-date 2027-01-31. **Defect** (CSS Grid 2 §12.1
> steps 3 and 4: "re-resolve the sizes of the grid columns with the new min-content and max-content contributions
> (once only)"). `layout_grid` sizes columns, then rows, once. Page, main derived and not measured: columns `auto`,
> rows `40px`, `justify-content: start`, a `vertical-rl` item with four 20px inline-blocks: column 20, should be 40.
> Trigger: the plan of PR 4 of docs/plans/2026-12-intrinsic-contribution-producer.md.

> **New: `#11-flex-automatic-minimum-from-content-sizes`** — Owner Layout, Re-eval-date 2027-01-31. **Defect**
> (CSS Flexbox 1 §4.5: the content size suggestion is the min-content size). On a horizontal main axis
> `compute_automatic_minimum` in crates/layout/elidex-layout-flex lays the item out at 1px, which gives about 1px
> for a block item with `width: auto`. It should read the min-content of `content_sizes`. Page, main derived: a
> row, an item with `min-width: auto` holding an 80px inline-block, `flex-shrink: 1`, in 50px: the item is 50,
> should be 80. Trigger: before `#11-min-size-initial-value-auto`, which makes this the common case (S1 of §4.4 of
> docs/plans/2026-12-grid-block-size.md); it is a part of PR 5 of the intrinsic plan that stands alone.

> **New: `#11-grid-zero-fr-panel-keeps-its-space`** — Owner Layout, Re-eval-date 2027-03-31. **Observation, not a
> defect.** A common open/close panel (rows `0fr`, the item `overflow: hidden`) keeps the space of its content
> under the closed row: grid 40 around a row of 0, the specification's value (CSS Grid 2 §12.5 step 3.1). Core does
> not change. What receives it is a decision of the compat layer or a question to the specification's editors.
> Rows `minmax(0, 0fr)` give no space. Trigger: the 100-site check shows such a panel.

## §9. Decision: two phases (PM 3094, PM 3100, PM 3109)

**Is the space of a grid with `height: auto` indefinite, also under a definite `max-height`?** In phase 1, yes; in
phase 2 it is the definite size that phase 1 found (specification: §12 steps 2 and 3; §5.2: "the grid container’s
auto block size is its max-content size"; step 1 of §12.5: "first laid out under min/max-content constraints to find
the size, then laid out "for real" with that size"). The limits act between the phases; "In all cases, clamp the
available grid space" (§12.2) holds for phase 2, which runs for grids without a limit, too. The letter of §12.5
stands for phase 1. The bases of phase 2 until G4 are in §4.4; with them no PR before G4 waits for L1.

## §10. What was checked, and what was not

| | |
|---|---|
| Read on the branches that land first | Geometry PR 2 at df7fc637f: `limits_by_parent`, `for_box` and `limits` of `AxisSizing`, its change to `layout_grid` (the arm for the depth limit reads `used_block`). Flexible lengths at b7684ac67: `max_content_size`, `main_contribution`, `measured`; `flexible_lengths.rs` was not read, the page of §5 follows Flexbox §9.7 |
| Open after the reviews | (1) Phase 1 keeps S and no redo of its own: with flex factors below 1 a redo inside phase 1 would give a smaller size than the limit; this plan reads "the grid container’s inner size when it’s sized to its max-width/height" as the limit itself. (2) The S1 page of §8 and the page of `#11-grid-sizing-not-re-resolved` are the least sure of the derived values |
| Read at 0cea50198 | track.rs whole; lib.rs lines 1 to 700 and the collapse function; in helpers.rs `measure_item_content`, both contribution functions, `add_subgrid_axis_mbp`, `distribute_tracks`, `compute_grid_intrinsic`; in position.rs `area_input`, `measure_in_area`; `AssignedAxis`, `AxisSizing`, `resolve_explicit_height`; `layout_items_cross` and the layout calls of the flex crate. `GridItemSizing::resolve` and the subgrid detection of `collect_grid_items`, for `subgridded` (§4.2) |
| Read in the log | all 156 differences and the 6 counts. 61 of 78 pages differ: A 18, B 22, C 11, D 4, G 6 |
| Specification, by `webref body` | css-grid-2 `layout-algorithm`, `algo-terms`, `algo-init`, `algo-content`, `algo-grow-tracks`, `algo-flex-tracks`, `algo-stretch`, `min-size-auto`, `track-sizes`, `track-sizing`, `subgrids`, `intrinsic-sizes`, `auto-repeat`, `grid-align`, `algo-grid-sizing`, `fr-unit`; css-gaps-1 `gap-percent`; css-sizing-3 `cyclic-percentage-contribution`. "Scrollable overflow value" is css-overflow-3 §3.1 (`webref dfn`); its text was not read |
| Not run | Nothing was built. Every "derived" value, the layout counts of §4.4, and the claim that G1 does not move `auto` columns of items with `width: auto` |
| Looked up afterwards by the driver | On main `resolve_content_width` applies no limit; geometry PR 2 removes it, and a vertical grid's stated width then comes from `definite_content_size`, which clamps once, as §4.2 has it. `resolve_explicit_height` has one other caller, the table; it does not change. The suites of elidex-wpt name no css-grid directory, so the tests of §6 are the only coverage. Row 81 of the baseline plan has neither a flexible row nor a limit, so phase 2 gives it the rows of phase 1 |
| Read, not run: the C-inline-grid pages | Main does shrink them (`dispatch_inner` calls `shrink_to_fit_input`), but `compute_grid_intrinsic` takes the growth limit of a flexible track, which stays unbounded, as its max-content size. So the available 300 wins. Row 2 of the intrinsic plan names this for an empty `fr` track; it holds for one with items, too, and G2 says so in the text of that row (§7) |
