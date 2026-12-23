# Nested balanced multicol: one search per container and key

Layout · slot `#11-multicol-nested-balance-exponential`, narrowed by PM 2723 A3-1 to the case of §6 · PM 2690
(proposal), PM 2711 (accepted as one per-PR unit; plan and `/elidex-plan-review` before code; Re-eval-date
2027-02-28 since PM 2775, was 2027-01-31), PM 2720, PM 2723, PM 2729, PM 2730 · planning base main 9e06a7d52 ·
**on hold, and not built as a mechanism of its own** (PM 2744, PM 2768; §1) · one crate (elidex-layout-multicol)

Revision 3, 2026-12-23. It applies the Codex plan review of a6d67ed72 (REVISE, IMP 3; PM records,
handoff/codex-lanes/dom/gate-a6d67ed7.md) and PM 2729 / PM 2730. The search's probe and trials now run at a fixed
origin (§5.9). A cut-off anywhere below a search is reported to it, and such a search is not remembered (§5.4). The
linear cost has a second and a third condition (§6). The final pass needs a prerequisite PR,
`#11-block-stack-cursor-absolute-coordinates` (§10.1, PM 2737 O7). The code cited here is the same at 0d1f69185: no
file under crates/layout, crates/core or crates/css changed since 9e06a7d52 (`git diff --stat`). §11 maps the findings. Rev 1: 6bfff6643. Rev 2: a6d67ed72.

"Read" marks a fact taken from the source at 9e06a7d52. "Derived" marks a number worked out from the code and
not run in the engine; the numbers of §7 were also checked with a script that models the fill in f32.
No cargo command was run for this memo. The proposal is handoff/layout/multicol-balance-proposal.md in the PM
records; §4 lists where it does not match 9e06a7d52.

## §1. Purpose

**Decided since (PM 2768, 2026-12-23):** the umbrella (docs/plans/2026-12-layout-reuse-within-pass.md) builds no
kept result now. Nested balanced multicol is one of its named exponential shapes, with receiver
`#11-kept-layout-result-shapes-above-constant`; if it has to be fixed, the umbrella's units K0 and K1 are built, and
the memo below is not revived as a mechanism of its own. So "lands after BX-2b" no longer applies, and the duties
PM 2729 gave this plan (O1: read the style generation once it exists; O2: a BX-0 census row and a place in BX-1's
closed set for `ColumnBalanceMemo` and `BalanceSearch`) lapse with the components. One premise below is false
(PM 2767): the fixup calls inside layout do write the tree below a table one of whose parts is a slot, which the
walk leaves out; where §4 and §9 say they find nothing to do or are no-ops, read "for the parents the walk
visits". The call in `dispatch_inner` stays until BX-4.

**On hold: no code starts from this plan as it stands** (PM 2744). It is reviewed again after the umbrella for one shared
mechanism, in which flex, grid, tables and multicol use the result of a first layout again when a second one has the same
inputs. That umbrella decides whether the memo below becomes a user of the mechanism or is dropped. The premise that
failed: this plan needs no general mechanism, because the intrinsic plan removes the repeated layouts of flex, grid and
tables. Measured on main 978424cb5 (layouts of the innermost box, all sizes auto), one level of nesting multiplies them by
3 for flex and by 4 for grid and tables. The intrinsic plan removes the measuring layouts only, which leaves 2 per level
(derived), so nesting stays exponential.

`fill_columns_balanced` (crates/layout/elidex-layout-multicol/src/fill.rs) lays its children out in up to 12
passes: one unconstrained probe (`probe_total_height`), up to `MAX_BALANCE_ITERATIONS` = 10 trial passes
(`fill_columns_sequential` at a trial height, capped at `count + 1` columns), and one final pass at the
converged height (read). A balanced multicol inside one of those children is laid out once per pass and runs
its own search each time, so a chain of d nested balanced containers lays its innermost content out up to
12^d times (§6).

CSS Multicol 1 §7.1 defines `balance` as "Balance content equally between columns, as far as possible", and
§7 says user agents "should try to minimize variations in column height"; neither gives an algorithm. The
search and its cost are engine-defined, so the fix is decided by elidex's principles, not by the specification.

The change: while a balanced search is in progress, a nested balanced container remembers the outcome of its
own search in an ECS component on its entity, keyed by the inputs that decide that outcome. When an enclosing
pass lays it out again with an equal key, it skips the search and runs only the pass its search ended with.

The search keeps its algorithm, but its probe and trial passes run at a fixed origin instead of the container's
position. On main the f32 rounding of that position reaches the result, so the same content can balance to another
height elsewhere on the page. After the change the resolved height depends on the content and not on the position
(§5.9). That changes results on main also for a multicol that is not nested; §5.9 says when.

The memo is a per-entity value kept during a layout pass, which is the kind of value intrinsic plan
(docs/plans/2026-12-intrinsic-contribution-producer.md) §10.1 D5 governs (architect's condition 4, PM 2107). It
follows D5 (PM 2723 A5-2): a component on the entity, invalidated by the existing rendering-input version and
not by a pass number of layout's own, landing after BX-2b and BF-2 (§5.3, §5.8). So layout keeps one rule for
such values (One issue, one way).

Not in scope:

- A general layout-result cache. PM 2711 excluded it because of the premise above; PM 2744 withdraws that, and the
  umbrella owns the question. The intrinsic plan removes the probe layouts that flex, grid and table make to
  measure (its §5.3), by measuring instead of probing. Layouts that need a box stay
  (flex cross size, grid item placement, positioned layout, table cell layout, and the scroll-frame probe of
  `dispatch_layout_child`); see E2.
- A cap on nesting depth or on trial passes. Either changes results.
- Reuse across layout runs. `layout_tree` relays the whole tree every run and has no incremental model (read:
  its comment "no incremental / staleness model"). The rendering-input version has no style part at 9e06a7d52
  (§4, claim 2; PM 2729 O1), so the scope stays the memo's lifetime bound (§5.3).

## §2. Coupled invariants

This work is edge-dense: the correctness of the key crosses fragmentation, the probe flag and persisted render
state (PM 2711). PM 2711 accepted it as one per-PR unit, with this plan and `/elidex-plan-review` before code
(PM 2723 A3-2), so it ships as a single PR (§3).

- **K — Key completeness.** Inside one scope (S), two layouts of a container with equal keys give the same
  balance outcome. The key holds the rendering-input version and every layout input the search reads that can
  differ between two layouts inside a scope (§5.2). The container's position is not such an input, because the
  search runs in a frame of its own: origin (0, 0) and no enclosing scroll edges (§5.9).
- **S — Scope.** A container reads or writes its memo only while an enclosing balanced search is in progress.
  No memo and no marker survives the end of the outermost search, whether it returns or unwinds (§5.3).
- **P — Probe.** `is_probe` decides render-state writes only. A probe layout reads and writes the memo like
  any other layout; a hit runs its pass with the caller's `is_probe` (§5.5).
- **F — Fragmentation.** The fragmentainer context is not in the key, because `layout_multicol` does not read
  it. A layout that carries a break token (a continuation) neither reads nor writes the memo (§5.6).
- **W — Last writer.** A remembered search's last pass is the last writer of every component the search
  writes under the container, and it runs at the container's real position. A hit runs exactly that pass, so the
  state after a hit equals the state after a miss. A search is not remembered when any fill in its last pass, its
  own or a descendant's, was cut off with content left (§5.4).
- **C — Cost.** Each container whose search is remembered searches once per distinct key per scope. Under the
  conditions of §6, a chain of d containers lays its innermost content out 1 + Σ(p_k − 1) times, where p_k is the
  number of passes of container k's search.

| Pair | Required intersection |
|---|---|
| K × S | Inputs not in the key (computed style, font database) must not change inside a scope. Style is resolved before layout, and after BX-4 layout writes no `ComputedStyle` and no tree: BF-2 (landed) runs table fixup before layout; the writer-removal PR deletes the blockify write of `collect_grid_items` and the style save and restore around the grid item probe; BX-2b removes table layout's own fixup calls for a table the walk did not leave out; the call in `dispatch_inner` and the left-out exception go with BX-4 (PM 2767, PM 2775; §5.8). The version in the key catches a tree, text or attribute edit that reaches a scope anyway (a test that edits inside a scope it opened, M2 (b)). |
| K × P | `is_probe` is not in the key, so an outer probe pass and the outer final pass share a nested container's entry. That is sound because no reader of `is_probe` changes a block extent: its readers gate the fragment-store push, the column shift, positioned layout and the `InlineFlow` write (read, §9). |
| K × F | The fragmentainer context is not in the key. The outer probe pass gives a nested container none, and each trial pass gives it one whose size is that trial's height. Because `layout_multicol` reads neither field, the outcome is the same, and leaving them out is what lets the outer passes hit. |
| K × W | The memo holds a height (or "empty"), not geometry. A hit recomputes the render state by running the final pass at the current position, so a wrong key could at worst give a wrong height. Geometry of an earlier position could survive only where that pass does not reach, and a search with such a place is not remembered (§5.4). |
| K × C | Every key field that differs between outer passes costs one search per distinct value. The position is not a field, so a container that moves between outer passes still hits. A nested container with a percentage `height` or `max-height` gets a different key in every outer trial pass, because its outcome depends on that trial height (E1, §6). |
| S × P | An outer probe that reaches a balanced container opens and closes its own scope, and the memos written under it are removed when the scope ends. So nothing a probe writes outlives the final layout (intrinsic plan §2, C × F). |
| S × F | A continuation inside a scope neither reads nor writes. Outside a scope there is nothing to read. |
| S × W | The markers of a scope are also the way a cut-off reaches every enclosing search (§5.4). Closing a scope removes only `ColumnBalanceMemo` and `BalanceSearch` (NEW), never render state. After a run, and after an unwind out of a search, no entity holds either component (cases M2, M4 and M6). |
| S × C | The outermost container never hits, because no scope encloses it. Each layout of the outermost container by another formatting context (a flex cross-size layout, grid placement, table cell layout, the scroll-frame probe in `dispatch_layout_child`) is a new scope, which costs what §6 gives for one layout again (E2). |
| P × F | The continuation guard reads `break_token` only. It does not depend on `is_probe`. |
| P × W | `InlineFlow` is written only when `is_probe` is false, and cleared only then, except at the two early returns of `layout_inline_context_fragmented` (no items, no usable font), which a probe and a final pass reach alike (read: the module doc of inline/reconcile.rs). Under an outer probe, a hit therefore writes no flow and shifts none, exactly like today's search under that probe. Under the outer final pass, it writes the flows today's final pass writes. |
| P × C | Letting probes read is what makes the outer probe and trial passes (11 of 12) hit. If only non-probe layouts could read, every outer probe and trial pass would search, and the cost would stay exponential. |
| F × W | A nested container placed after an outer break (fragmentainer present) is still laid out whole. The final pass writes its geometry at its position in that outer pass, and the outer column shift moves it as today. |
| F × C | At 9e06a7d52, fragmentation adds no searches, because no multicol is split. When multicol fragmentation exists (`#11-multicol-fragmentation`), each continuation costs a full search (§5.6). |
| W × C | A hit costs exactly one pass: the final pass, or the placing pass for an empty outcome. That is the pass the miss ends with. Because the earlier passes ran at the fixed origin, an empty outcome costs one placing pass more than on main, and a search with a cut-off costs two passes more and is not remembered, nor is any search around it (E4). |

## §3. Spec coverage map

The skeleton is from `.claude/tools/webref coverage-map`, and the quoted prose is from `.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS MULTICOL 1 §7 Filling Columns | balanced columns "minimize variations in column height"; method unspecified | balanced; sequential (untouched) | `fill_columns_balanced` | ✓ | yes |
| CSS MULTICOL 1 §7.1 Column Balancing: the column-fill property | `balance`: "Balance content equally between columns, as far as possible"; the property governs "content in a multi-column line that does not immediately precede a spanner" | `balance`; `auto` with a definite height is sequential and untouched; auto height balances, which is engine-defined (§7 and §7.1 have no sentence for it); **not implemented, pre-existing and untouched:** content that immediately precedes a spanner is balanced whatever `column-fill` says (receiver `#11-multicol-balance-before-spanner`, PM 2729 O3), and `balance-all` is not parsed (receiver `#11-multicol-fragmentation`, PM 2729 O4) | `layout_normal_segment` → `fill_columns_balanced` | ✗ | yes |
| CSS MULTICOL 1 §3.4 The Pseudo-algorithm | used column count and width | the geometry in the key | `compute_column_geometry` | ✓ | yes |
| CSS MULTICOL 1 §8.2 Pagination and Overflow Outside Multicol Containers | overflow columns; they "can affect the height" | uncapped final pass (`u32::MAX`), replayed by a hit up to `MAX_OVERFLOW_COLUMNS` | `fill_columns_sequential` | ✓ | yes |
| CSS MULTICOL 1 §6.1 Spanning An Element Across Columns: the column-span property | segments between spanners | one memo entry per segment | `split_segments` | ✓ | yes |
| CSS BREAK 3 §2.2 Nested Fragmentation Flows | breaking a fragmentainer F "splits the fragmentainer into two fragmentainers (F1 and F2)"; with CSS Multicol 1 §7.1 ("In fragmented contexts, only the last fragment is balanced") and §3.4 ("user agents may perform this calculation on a per-fragment basis"). The "new row of columns" sentence of §2.2 is a Note and is not the base | not implemented at 9e06a7d52 (§4 claim 3), slot `#11-multicol-fragmentation`; the continuation guard | `fill_columns_balanced` guard | ✗ | yes |
| CSS BREAK 3 §5.1 Breaking into Varying-size Fragmentainers | fragmentainer size may differ per fragment | the reason a continuation is not a function of the key | guard (§5.6) | ✗ | no |

**Breadth**: K=2 specs, M=7 entries (verified 2026-12-22 by `.claude/tools/webref coverage-map`). **Split
decision**: single PR, because PM 2711 accepted this slot as one per-PR unit: one crate, two components,
plan-review before code (PM 2723 A3-2). The coverage-map verdict ("ok") measures breadth only and is not the
reason.

### §3.1 User-input touch audit

- Page CSS controls the nesting depth, `column-count`, `column-width`, `column-fill`, heights and
  `max-height`, so it controls both the cost and the key. The change makes the cost linear in depth under the
  three conditions of §6.
- A page can still build each of the three shapes outside those conditions, and the cost is then exponential in
  depth: percentage heights, a search cut off at the column cap, and re-placement at a column break. Receiver:
  `#11-multicol-nested-balance-residual-cost` (Owner Layout, Re-eval 2027-03-31; PM 2723 A3-1, PM 2730).
- Adjacent pre-existing code: `MAX_OVERFLOW_COLUMNS` (1000) bounds the final pass, both today and on a hit;
  `MAX_LAYOUT_DEPTH` (1000) bounds nesting. Exposure: lower under the conditions of §6; higher
  by two passes per layout of a container with a cut-off below it (§5.4); no new input reaches the engine.

## §4. What 9e06a7d52 has, and where the proposal differs

| Proposal claim | At 9e06a7d52 (read) | Consequence here |
|---|---|---|
| 1. The key reads "the layout generation of the pass", which `RowTracks` and others already carry | `LayoutInput`'s `layout_generation` is the paged-media page number: "0 = non-paged, always visible" (crates/layout/elidex-layout-block/src/lib.rs). `RowTracks` (crates/layout/elidex-layout-table/src/tracks.rs), `LayoutBox`, `InlineFlow::single` and `EmptyContainerParams` carry the same value, so per-page painting can gate on it. It is the same in every screen layout. The only per-pass counter is `screen_generation` on `EcsDom` (crates/core/elidex-ecs/src/dom/geometry.rs, bumped in `screen_layout_pass`), which is private and only for screen passes: paged layout does not bump it | **Wrong.** No layout generation distinguishes passes. The key leaves `layout_generation` out (§5.2). D5 also forbids a pass number of layout's own |
| 2. The key holds "the DOM/style versions of the subtree" | The rendering-input version of dependency-order.md §4 (X32) exists in code only as its tree part: the World's counter `descendants_version` (crates/core/elidex-ecs/src/dom/mod.rs:110, private), copied up the ancestor chain into each entity's `inclusive_descendants_version`, which `EcsDom::inclusive_descendants_version` (:799) returns. `advance_descendants_version` (:746) bumps it for tree mutation, text, attribute and slot changes (§9). Style: no version counter exists (`git grep -n -i 'style_version\|styleversion\|style_generation'` gives 0 hits under crates/; the control `git grep -n 'inclusive_descendants_version'` gives hits). `LinkStylesheet.version` exists only for one linked sheet. No component write (`ComputedStyle`, `LayoutBox`, `InlineFlow`) bumps a version | **Half wrong.** The tree part is in the key. There is no style part, so a memo cannot outlive the time in which style is immutable. That time is the scope (§5.3). What is missing is PM 2729 O1 (§10.1) |
| 3. The key holds "the fragmentainer context", and a container split across outer columns has a different key per fragment and gets no reuse | Every child of an outer column inherits that column's `fragmentainer` (crates/layout/elidex-layout-block/src/block/children/stack.rs builds the child input with `..*input`), whether or not the child splits. In each trial pass its `available_block_size` is that trial's height, and in the probe pass it is absent. `layout_multicol` reads neither `input.fragmentainer` nor `input.break_token`, and returns `lb.into()`, whose break token is `None` (`From<LayoutBox> for LayoutOutcome`). So no multicol is split at 9e06a7d52: the outer column treats it as unbreakable | **Wrong twice.** Keying on the context would make every nested lookup miss and leave the cost at 12^d. Being "split" never happens. The key leaves the context out, and a continuation guard covers decision 6 (§5.6). The missing fragmentation is a spec gap (§3, CSS Multicol 1 §7.1 and §3.4, CSS Break 3 §2.2), slot `#11-multicol-fragmentation` (PM 2720 D2) |
| 4. 12 passes: probe, up to 10 trial passes, final pass | Read as stated. The trial loop also stops when `high − low < 1.0` | **Right**, as an upper bound: p_k = 12 exactly when the initial interval is at least 512 (§6) |
| 5. "the definitive pass still lays out and writes every child" | Right when the search resolves a height and the final pass needs at most `MAX_OVERFLOW_COLUMNS` columns. When `total_height <= 0`, the search returns after the probe pass with no final pass | **Incomplete.** An empty outcome has no final pass (§5.4). A final pass can also leave content unlaid below a child it did reach: a `column-fill: auto` descendant that is cut off (§5.4) |
| 6. The axis "persisted inline flows the definitive pass overwrites" | A probe does not write `InlineFlow`, and clears it only at the two early returns (no items, no usable font) that do not depend on `is_probe`: the write and `clear_inline_flows` are gated on `!env.is_probe` in inline/reconcile.rs (the PR#316 R2/R3 guards). The doc of `fill_columns_balanced`, which says the probe "persists a generation-0 `InlineFlow`" that the final pass overwrites, is stale | **Stale premise.** The final pass of a non-probe layout is the only flow writer, and a hit runs it (W). This PR rewrites that doc paragraph (§5.7) |
| 7. The probe flag suppresses a nested container's writes | Read: `is_probe` gates the store push and the column shift (`position_column_fragments`), positioned layout (`is_cb`), and the flow write. `LayoutInput::probe` sets it, and every child input inherits it | Right. Used in P |
| 8. "the method is VM-defined" | Layout has no VM | Wording only: engine-defined (§1) |
| 9. The home is elidex-plugin or elidex-layout-multicol | — | elidex-layout-multicol (§5.1) |

Other facts read for this plan:

- `layout_multicol` has one production caller, `dispatch_inner` in crates/layout/elidex-layout/src/layout/mod.rs
  (verified 2026-12-22 via `git grep -n 'layout_multicol(' -- crates ':!**/tests/**'`). Every nested multicol
  layout (column children, spanners, flex, grid and table items, atomics laid out through `LayoutEnv`) goes
  through it, so a memo in `fill_columns_balanced` covers all of them.
- The `no_probe` mark added by #1159 lives on `LayoutEnv`, and only the intrinsic measure reads it.
  `LayoutEnv::from_input` sets it off, and the measure treats a multicol as a block
  (`#11-multicol-intrinsic-size-as-block`), so `no_probe` never reaches `fill_columns_balanced`. The memo does
  not touch it.
- The search reads these fields of the container's input (read in fill.rs): `containing.width` (in a vertical
  writing mode only), `depth`, `viewport`, `scroll_limits`, `font_db`, `layout_generation` and `is_probe`.
  `layout_multicol` itself derives `content_inline`, `definite_height` and `max_block_size` from `assigned`,
  `basis` and `containing`. `build_column_input` sets a column child's block-axis basis to the fragmentainer
  size, which is the trial height in a trial pass (this is why a percentage height depends on it, §6).
- **On main the resolved height depends on the container's position.** `stack_block_children` starts its cursor at
  the absolute block position, adds each child's extent to it, and subtracts the start again to get the consumed
  size (stack.rs:78–83, :448, :452, :565). In f32 the sum rounds at the magnitude of the position: a 1.9999px child
  at y = 8192 consumes 2, at y = 0 it consumes 1.9999. §5.9 and M7 give the case.
- `ScrollLimits` holds the edges of the enclosing scrollport in absolute coordinates. Besides out-of-flow layout, the
  placement of in-flow grid items reads them (`place_axis`, grid position.rs:745): an item that overflows its area is
  moved less when it would pass the edge. The item's place moves the grid's first baseline, and table rows and flex
  lines size themselves from baselines (`cell_baseline`, table lib.rs:64; `compute_line_cross_sizes`, flex algo.rs).
  So the edges can change a block extent.
- Positioned layout never runs in a probe: every production caller of `layout_positioned_children` and the grid's own
  positioned step is gated on `!is_probe` (block mod.rs, flex, grid, table and multicol lib.rs, and
  `finish_initial_positions` in layout/mod.rs), or runs after layout.
- Nothing on the layout path catches an unwind (`git grep -n catch_unwind -- crates` hits elidex-ecs slot
  mutation, its tests and parser tests only). The drop guard of §5.3 does not rely on this.
- Layout writes no tree and no style in production at 9e06a7d52, but the code that could is still there until
  BX-2b. The call of `wrap_misparented_table_parts` in `dispatch_inner` finds nothing to do on the parents the walk
  visited (not below a table one of whose parts is a slot; §1, PM 2767), because the fixup
  walk of BF-2 (#1156, 7ab7fc96f, an ancestor of 9e06a7d52) has run before layout (its comment at
  crates/layout/elidex-layout/src/layout/mod.rs:198–199). `blockify_item_styles` (crates/layout/elidex-layout-grid/src/helpers.rs:32,
  called once at lib.rs:205) writes only when `display.blockify()` differs, and the style pass's
  `adjust_display` (crates/css/elidex-style/src/resolve/mod.rs:193) has already blockified every child of a
  flex or grid container. So the write is a no-op, as the BX-2 plan (docs/plans/2026-12-render-constructs-bx2-box-relation.md §4.1) says.

## §5. Design

### §5.1 Where the component lives

`ColumnBalanceMemo` (NEW) and the marker `BalanceSearch` (NEW) are `pub(crate)` components defined in a new
module, crates/layout/elidex-layout-multicol/src/memo.rs (NEW).

- `BalanceSearch` has one field, `cut_off: bool` (§5.4). `ColumnBalanceMemo` holds the entries of §5.3.
- They are per-entity state that is `Send + Sync` and holds no per-VM identity handle, so by the
  Side-store→component rule the state is a component on the container entity, not a map keyed by entity. D5
  asks the same ("a component on the entity, not a table beside the tree").
- Only this crate's fill (fill.rs) writes or reads them, so no other crate needs the types. elidex-plugin holds
  types that several crates read (`LayoutBox`, `MulticolInfo`, which render reads). elidex-ecs holds DOM state
  and render state that crosses crates (`InlineFlow`, `ColumnFlowSlice`). Putting a private memo in either
  would widen a shared surface for one reader.
- They are the first component types private to a layout crate (all existing components live in elidex-ecs or
  elidex-plugin, read). elidex-ecs already has module-private components (`PendingProjection`,
  `PreparedProjection` in crates/core/elidex-ecs/src/dom/slot/evidence.rs), so the shape has precedent. A hecs
  component needs no registration, so nothing outside the crate changes.
- **Why a marker and not a field on `LayoutInput` / `LayoutEnv`.** "This entity is being searched" is a fact
  about one entity, so ECS-native first gives it a marker component, and the scope test is a query. A field
  passed down would have to survive every formatting context between two balanced containers (block stacks,
  flex, grid and table items, positioned layout, the scroll-frame probe). Each of those builds its child input
  through its own constructor, and a field survives only where the constructor copies it: `LayoutEnv::from_input`
  resets `no_probe`, for example (read, crates/layout/elidex-layout-block/src/lib.rs). The field would need a
  rule in every layout crate, while the marker keeps the change in one crate. The one risk a World marker adds,
  a marker left behind by an unwind, is closed by the drop guard (§5.3). The same marker carries the cut-off report
  back to the searches (§5.4).

| OO layout idiom [contrast] | ECS form here |
|---|---|
| A cached balance height as a field of a multicol layout object | `ColumnBalanceMemo` on the container entity |
| Invalidation by dirty bits propagated up a layout tree | The rendering-input version in the key (a version counter), with a lifetime bounded by a marker query |
| A "currently balancing" flag on a context object passed down | The `BalanceSearch` marker component; the scope test is a query for any entity holding it |
| An "incomplete" status returned through every layout result | `cut_off` on the marker, written by one query over the open markers |

### §5.2 The key

`BalanceKey` (NEW), compared field by field (`PartialEq`; f32 fields compare exactly, and a NaN never
compares equal, so it can only miss). **It is taken once, at the search's start** (step 1 of §5.3), before the
search runs, and the same value is stored at step 4. If something bumped the version during the search, the
stored key no longer matches the next layout: one extra search, never a wrong hit.

| Field | Source | Why it is in the key |
|---|---|---|
| `first_child: Entity` | `children[0]` of the segment | Identifies the segment. A container with spanners searches once per segment (§3; CSS Multicol 1 §6.1) |
| `tree_version: u64` | `dom.inclusive_descendants_version(container)` | The rendering-input version, as D5 requires: the part that exists at 9e06a7d52 (§4, claim 2). After BX-4 no production write reaches it inside a scope (K × S). It is the invalidation for an edit that does (a test that edits inside a scope it opened, M2 (b)) and the mechanism that stays if the lifetime bound is ever lifted (PM 2729 O1) |
| `geometry: ColumnGeometry` | `env.geom`: count, width, gap | Column count and width decide every trial pass. They are a function of style and of the available inline size, which no version covers. The gap is not read by the search; it stays because it is part of the same value, constant for a given width, so it costs no hit. `ColumnGeometry` gains `PartialEq` |
| `max_block: Option<f32>` | the `max_height` argument; `None` = unbounded | The search's upper bound: `min(definite, max-block-size)` or `max-block-size` alone (`layout_normal_segment`). It is a layout input (a percentage resolves against the enclosing trial height, §6), which no version covers |
| `writing_mode: WritingModeContext` | `env.col_ctx.wm` | Selects the block axis of every pass. It is style, which no version covers at 9e06a7d52; inside a scope it is constant, so it adds no miss |
| `vertical_inline_containing: Option<f32>` | `env.input.containing.width` when the writing mode is vertical, else `None` | `build_column_input` and `probe_total_height` read it only in a vertical writing mode. A layout input |
| `depth: u32` | `env.input.depth` | `MAX_LAYOUT_DEPTH` cut-offs below depend on it. A layout input |
| `scroll_measuring: bool` | `env.input.scroll_limits.measuring` | The frame probe of a scroll container (`dispatch_layout_child`) sets it, and scroll containers below it then set no edges of their own, which can change an extent (§4). It has two values, so a container below a scroll container searches at most twice instead of once |
| `viewport: Option<Size>` | `env.input.viewport` | Read by the passes (fixed containing block). The version does not cover it (BX-2 plan §7.3, "Limit"). It is constant inside a scope, so it adds no miss |

D5 says a kept value "answers one question, and the version does not tell two apart (axis, constraint, percentage
reference, subgrid tracks, depth left, the 'no probe' mark): either only content sizes are kept, or the key names
the rest". The memo keeps a height, not a content size, so the key names the rest: axis → `writing_mode`;
constraint → `geometry`, `max_block`; percentage reference → `max_block` and `vertical_inline_containing`; depth
left → `depth`; the "no probe" mark never reaches the search (§4); a multicol has no subgrid tracks.

Left out, each with its reason:

- **`fragmentainer`, `break_token`:** `layout_multicol` reads neither (§4, claim 3). A continuation is excluded
  by the guard (§5.6), not by the key.
- **`layout_generation`:** it is a page number (§4, claim 1). It feeds only the stamps on `LayoutBox` and
  `InlineFlow`, never a size. The scroll-frame probe in `dispatch_layout_child` sets it to 0 while the real
  layout keeps the page number, so keying on it would cost one search per scroll container on the path.
- **`is_probe`:** it gates writes only (P).
- **The container's position and the edges in `scroll_limits`:** both can reach the result on main (§4), so
  leaving them out is sound only because the search does not see them: its passes run at (0, 0) without enclosing
  scroll edges (§5.9).
  Putting the origin in the key is rejected (PM 2730): it would keep the defect that a height depends on the
  position, and every container that moves between outer passes would miss.
- **`float_ctx`:** each column establishes its own block formatting context with `float_ctx: None`.
- **`font_db`:** one per run.
- **Computed style of the content:** no style part of the version exists (§4, claim 2; PM 2729 O1), and style
  does not change inside a scope (K × S).

The key is computed from values `layout_multicol` already holds, plus one O(1) version read.

### §5.3 Invalidation and lifetime

**Invalidation is the version (D5).** Two layouts with equal keys have the same rendering-input version and the
same layout inputs, so the outcome is the same (K). **The lifetime is the scope** (PM 2723 A5-2): a memo exists
only while the balanced search during which it was written is enclosed by a search that is still running. The
scope is not part of the key; it bounds the time in which the parts the version lacks (style, viewport) cannot
change. Inside that time layout is the only code that runs on the `EcsDom`: it holds `&mut EcsDom` and is
single-threaded, and after BX-4 it writes neither style nor tree (K × S).

`BalanceSearchGuard` (NEW) holds the `&mut EcsDom` for the search, derefs to it, and owns the marker:

1. On entry, `fill_columns_balanced` takes the key (§5.2) and asks whether any entity holds `BalanceSearch` (a
   query; at most one marker per container being searched, so at most d markers). If one does, a scope is open.
2. If the scope is open and the layout is not a continuation, it looks up the key in its own
   `ColumnBalanceMemo` entries. On a hit it replays (§5.4) and returns.
3. Otherwise it creates the guard, which inserts `BalanceSearch` on its own entity, runs the search
   through the guard (`balance_search` (NEW): the current body with the frame of §5.9 and the last pass of §5.4),
   and drops the guard. The guard's `Drop` removes the marker; if no entity holds `BalanceSearch` after that, the outermost search has ended, and
   it removes every `ColumnBalanceMemo` (one query, then `remove_one` per entity). `Drop` ignores the results of
   `remove_one`, so it cannot panic while unwinding.
4. If a scope was open at step 1, the layout is not a continuation and the outcome is rememberable (§5.4), it
   appends `(key, outcome)` to its memo. Entries are a `Vec`, one per distinct key in the scope, so keys that
   alternate never search twice. A scope that was open at step 1 is still open here (its marker belongs to an
   enclosing frame), so step 3 did not clear the memos.

So a change between two layout runs (style, viewport, DOM) can never meet a memo written before it. Early
returns (`children.is_empty()`, `total_height <= 0`) sit inside step 3, and a panic that unwinds out of a search
runs the same `Drop`. So the marker and the memos are gone after every return and every unwind (case M6), and
S does not depend on what code outside the crate does with an unwind.

### §5.4 The last pass, and what a hit does

`BalanceOutcome` (NEW) is `Resolved(f32)` or `Empty`. The probe and the trials run in the frame of §5.9; the last
pass runs at the container's real position:

- **`Resolved(h)`:** the last pass is `fill_columns_sequential(dom, children, env, h, u32::MAX, false)`, as on main.
  A hit runs the same call at the remembered height and returns `(fragments, h)`. The caller then runs
  `position_column_fragments` with the caller's `is_probe` as today.
- **`Empty`** (`total_height <= 0`)**:** main returns after the probe, whose boxes are then the final ones. Here those
  boxes are at the fixed origin, so the search runs one **placing pass**: `probe_total_height` at the real position.
  It writes what main's probe writes. A hit runs the placing pass. Both return `(Vec::new(), 0.0)`.

Why the state equals a miss's (W): when nothing was cut off, the last pass lays out the full child set and
everything below it, while the trial passes lay out a prefix capped at `count + 1` columns. So every entity an
earlier pass writes is written again by the last pass. The fragment store, the column shift and `InlineFlow` are
written only when `is_probe` is false, and the trial passes run with `probe = true`.

**A search that contains a cut-off is not remembered (PM 2730).** A fill that stops at `MAX_OVERFLOW_COLUMNS` with a
break token left does not lay out the rest, which keeps the box an earlier pass wrote (the class #292 fixed). The
fill need not be the search's own. In the review's example a balanced C with `height: 10px` holds one D with
`column-fill: auto; height: 100%`. In C's probe D has no definite height, balances, and lays out all of its 1002
children; in C's final pass D is a sequential fill of 10px columns and stops after 1000. C itself has one column and
would be remembered, and a hit, which skips C's probe, would leave D's last two children where an earlier layout put
them.

- **Report.** When `fill_columns_sequential` stops at that cap with a token left, and it is not a trial pass
  (`probe` is false), it calls `report_cut_off` (NEW). That sets `cut_off` on every entity that holds
  `BalanceSearch`, in one query. Layout is single-threaded and a guard spans its search, so the open markers are
  exactly the searches that enclose the fill, whatever formatting contexts lie between them. This covers both
  callers: a balanced container's last pass, and a sequential container that has no search and no marker.
- **Why this form.** "This search is incomplete" is a fact about the searching entity, so it is state on the
  component that entity already holds, and the enclosing set is a query. A field on `LayoutOutcome` would have to be
  forwarded by every formatter between the two, the weakness §5.1 gives for a field on `LayoutInput`. A marker on the
  cut container would need a subtree walk to read and its own cleanup.
- **Read.** A search clears its own `cut_off` just before its last pass and reads it after. A cut-off that happened
  only in its probe or trials does not count for it, because its last pass laid that content out. It does count for
  the searches around it, and so does a token that points past the last child. Both only lose a reuse.
- **Placing.** With a cut-off, content the last pass did not reach has its box in the frame of §5.9, near the origin
  of the document. So the search then runs the placing pass and the final pass once more, both at the real position:
  the unreached content gets its unconstrained position in this container, and everything else its final one. For
  the search's own children that is main's state. Below a child, main can instead keep the box of its last trial
  pass that reached it. Such a search costs two passes more than on main (§6).
- Step 4 of §5.3 then stores nothing, for this search and for every search around it (case M5).

### §5.5 Probe layouts

A probe layout may read and write the memo.

- The remembered value is a height determined by the key. `is_probe` changes no block extent (K × P).
- A hit still runs the final pass with the caller's `is_probe`, so the store, shift and flow writes stay
  governed by the flag exactly as today. Under an outer probe, the nested final pass is a probe too, and it
  writes no render state.
- Memos die with their scope, so nothing a probe writes outlives the final layout (S × P).
- Forbidding probe reads would make the outer probe and trial passes miss (P × C).

### §5.6 Fragmented containers

- **No reuse for a continuation.** When `env.input.break_token` is `Some`, the container neither looks up nor
  stores. A continuation's outcome depends on what earlier fragments consumed and on that fragment's size
  (CSS Break 3 §5.1), and the key holds neither. At 9e06a7d52, `layout_multicol` ignores the token, so such a
  layout only arises when an `input` carries one (case M3 builds it). The guard is one line, and M3 tests it.
- **A present fragmentainer context does not disable reuse.** A nested container inside an outer column always
  has one (§4, claim 3). That is not a split, and the outcome does not depend on it.
- **Receiver of fragmentation:** `#11-multicol-fragmentation` (Owner Layout, Re-eval 2027-02-28; PM 2720 D2).
  Why deferred: `layout_multicol` neither reads nor returns a break token, which is a feature of its own (CSS
  Multicol 1 §7.1 balances only the last fragment in fragmented contexts; §3.4 lets the calculation run per
  fragment). Trigger: that slot's plan. Its plan puts the fragment's consumed size in the key or keeps this
  guard; the guard is the line that keeps K true until then. A known consumer of that slot is the "New
  fragment × available width" row of docs/plans/2026-11-multicol-definite-lengths.md (§2), which resumes a
  column group in a smaller area and so cannot run before multicol fragments; the row names the slot (PM 2729 O6).
  The slot also takes `balance-all` (PM 2729 O4).

### §5.7 Changes

| Path | Change |
|---|---|
| crates/layout/elidex-layout-multicol/src/memo.rs (NEW) | `ColumnBalanceMemo` (NEW), `BalanceSearch` (NEW), `BalanceKey` (NEW), `BalanceOutcome` (NEW), `BalanceSearchGuard` (NEW, with its `Drop`), and the functions `scope_open` (NEW), `lookup` (NEW), `remember` (NEW), `report_cut_off` (NEW) |
| crates/layout/elidex-layout-multicol/src/fill.rs (532 lines at 9e06a7d52) | `fill_columns_balanced` does steps 1 to 4 around `balance_search` (NEW, today's body moved), which builds a second `ColumnFillEnv` for the frame of §5.9, runs the last pass of §5.4 and returns whether the outcome is rememberable. `fill_columns_sequential` calls `report_cut_off`. Two `#[cfg(test)]` thread-locals beside `BALANCE_LIMIT`: `BALANCE_EVENTS` (NEW), recording `(Entity, BalancePass)` for `Probe`, `Trial`, `Place`, `Final` and `Replay`, and `MEMO_DISABLED` (NEW). The stale doc paragraph is rewritten (§4, claim 6) |
| crates/layout/elidex-layout-multicol/src/algo.rs | `ColumnGeometry` derives `PartialEq` |
| crates/layout/elidex-layout-multicol/src/lib.rs (676 lines at 9e06a7d52) | `mod memo;`; the comment on the auto-height branch of `layout_normal_segment` is relabelled (table below) |
| crates/layout/elidex-layout-multicol/src/tests/mod.rs | `mod balance_memo;` |
| crates/layout/elidex-layout-multicol/src/tests/balance_memo.rs (NEW) | cases M1 to M8 (§7) |

No file reaches 1000 lines, so no prerequisite split is needed. No other crate changes. The line counts are
re-read at the PR's base, after BX-2b (§5.8).

**Docstring requirement.** What each new or rewritten doc carries (CLAUDE.md, Spec citation: a decision of the
engine is labelled as one and not attributed to a specification):

| Doc | Carries |
|---|---|
| memo.rs module doc | CSS Multicol 1 §7: the balancing method is unspecified ("should try to minimize variations in column height"). The memo, its key, its version and its lifetime are engine-defined, and follow intrinsic plan §10.1 D5. States K, S and W in one line each |
| `BalanceKey` | engine-defined; each field's reason as in §5.2, and that the key is taken at the search's start |
| `BalanceSearchGuard` | engine-defined; S holds on every return and every unwind, because `Drop` removes the marker and, for the outermost search, every memo |
| `BalanceOutcome`, `remember`, `report_cut_off` | engine-defined; a search with a cut-off below it is not remembered, and why (the #292 class); why the open markers are the enclosing searches (§5.4) |
| `balance_search` | keeps the current doc's citations: CSS Multicol 1 §8.2 (overflow columns "can affect the height") and §7.1. Engine-defined: the frame of the probe and the trials and its reason, f32 rounding (§5.9); the placing pass (§5.4) |
| `fill_columns_balanced`, rewritten paragraph | engine-defined (the memo); the corrected `InlineFlow` statement (§4, claim 6) |
| fill.rs module doc | unchanged: CSS Multicol 1 §7.1 and §8.2 |
| lib.rs, auto-height branch of `layout_normal_segment` | today "Auto height → always balance (CSS Multi-column L1 §7)"; becomes engine-defined, since §7 and §7.1 have no sentence for auto height (§3) |

### §5.8 Landing order

- **After BX-2b (PM 2723 A5-2).** D5 waits for BX-2b and BF-2 "since until then layout writes styles and tree
  during a pass and fixup runs after the first measure, so a kept value can go stale within the pass". Both
  plans are in docs/plans/2026-12-render-constructs-bx2-box-relation.md:
  - **BF-2** (§4.3 there; slot `#11-intrinsic-measured-before-table-fixup`) runs the fixup walk at the start of
    layout and of the paged entry, with the old calls left in place. It removes **tree writes after the first
    measure**: before it, a table could be measured before fixup inserted its wrappers, and fixup then changed a
    container's children inside the pass. It has landed (#1156, 7ab7fc96f, an ancestor of 9e06a7d52).
  - **BX-2b** (§9 there; waits for BF-1 and BF-2, both landed) deletes the old fixup calls (in `dispatch_inner`
    and in table layout), the blockify write of `collect_grid_items`, and `save_descendant_styles` /
    `restore_descendant_styles` around the grid item probe (K8 there). It removes **every `ComputedStyle` write
    and every tree write from layout**, as this plan read it; after PM 2767 the call in `dispatch_inner` stays
    until BX-4 (§1). In production those writes are already no-ops at 9e06a7d52 for the parents the walk visits (§4), so
    BX-2b changes no result; it makes K × S structural (no code left that could write) instead of a fact
    argued from the code. It has not landed at 9e06a7d52.
- **`layout-table-track-boxes` and `l1-c1b1-block-references-main`** (both edit fill.rs, lib.rs or the tests of
  this crate) have landed, as #1090 (a289cad3c) and #1131, both ancestors of 9e06a7d52. The multicol files of
  `origin/layout-table-track-boxes` equal those of a289cad3c (read, `git diff --stat`). No order is left to set.
- **`#11-layout-box-retained-after-display-none`** (L1's plan 80e547fc, finding F1, not landed): it makes the
  empty branch of `fill_columns_balanced` (`total_height <= 0`) run a final non-probe pass. Whichever of the two
  PRs lands second makes that final non-probe pass the last pass of an `Empty` outcome, in place of the placing pass,
  for a miss and a hit alike (W).
- **After `#11-block-stack-cursor-absolute-coordinates`** (Owner Layout; PM 2737 O7): block stacking adds its cursor
  relative to its own start, so a break compares the same sum at every position. **§5.9 is reviewed again once that PR
  has landed**, before this plan's code: part of the frame may then be unnecessary, and the text here describes main
  without it.

### §5.9 The frame of the probe and the trials

**Rule (PM 2730).** The unconstrained probe and every trial pass run in a frame of their own: column origin (0, 0), and
`scroll_limits` with `x` and `y` set to `None`. Only the last pass, and the placing pass, use the container's real
position and scroll edges. In code, `balance_search` builds a second `ColumnFillEnv` whose `ColumnLayoutCtx` has
`content_origin` zero and `block_offset` 0 and whose `LayoutInput` and `LayoutEnv` have the two edges cleared, and
passes it to `probe_total_height` and the trial calls. No signature changes.

**Why.** Balancing asks for the smallest height at which the content fits (§1), which is a question about the content.
On main the answer also depends on the position, through f32 (§4). The review's example: C₁ with children [8192px
block, C₂], C₂ with one 1.9999px block. In C₁'s probe C₂ is at y = 8192: its total rounds to 2, low = 1, one trial at
1.5 breaks after the block, uses 2 columns, and is accepted, so the height is 1.5. In C₁'s later passes C₂ is at the
top of column 2, y = 0: the total is 1.9999, the interval is below 1, no trial runs, and the height is 1.9999. With
the search at the container's position, a memo would return 1.5 for both. In the frame, both layouts of C₂ run the
same arithmetic and give 1.9999. By induction this holds for whole chains: a nested search does not see its position,
so inside one trial of the outer search everything is a function of the outer key.

**What reads or writes an absolute position during a pass:**

| Reader or writer | In the frame |
|---|---|
| The block cursor, floats and clearance (`stack_block_children`, `FloatContext`) | Start from the column origin. A column establishes its own context, so no float of the real frame is read |
| `FragmentainerContext` | Holds a size, not a position |
| Relative offsets, table, flex and grid placement | Differences of positions inside the pass |
| Scroll edges (§4) | Cleared, because they are positions of the real frame. A scroll container inside the content sets its own edges in the frame (`dispatch_layout_child`). Left in, they would break K: a scroll container between two balanced ones has another position in each outer pass, and its edges can change the inner total |
| Positioned descendants, the fixed containing block (`viewport`) | Not laid out: both passes have `is_probe` set (§4) |
| Static positions | The fill drops those of `stack_block_children`; `layout_multicol` records its own from the real content origin |
| `LayoutBox`, `InlineClientRects`, row and row-group boxes: written with frame positions | The last pass writes them again at the real position. Where no final pass runs or it does not reach, the placing pass does (§5.4) |
| `MulticolInfo` | Relative to the container |
| `InlineFlow`, the fragment store | Not written by a probe (§4, claims 6 and 7) |
| `ColumnFlowSlice` | A probe writes no lines into it, and the fill drains it (§4, claim 6) |

**What changes on main for a multicol that is not nested:**

- The resolved height, where the f32 sum of the content at the real position differs from the sum at 0. That needs a
  position or sizes that are not exact at that magnitude; whole-pixel lengths and positions are exact and change
  nothing. PM 2737 accepts this difference. The difference is the rounding itself, or, where it decides whether a trial runs or fits, up to the
  interval at which the search stops (1.5 against 1.9999 above, at y = 8192).
- The number of columns of the final pass, as long as it sums at the real position. The prerequisite PR of §5.8 removes
  this before the frame lands (§10.1, PM 2737 O7).
- Content whose extent depends on the scroll edges (§4): its trials no longer see them (§10.1, PM 2737 O7).

**Existing tests that could move:** those with a balanced container at a fractional position, or with fractional sizes
at a position other than 0. None was found (read): this crate's tests lay the container out at (0, 0), and their
paddings, spanners and preceding siblings are whole pixels; the multicol cases of elidex-layout (basic, references,
flex_assignment, grid_alignment, formatter_sizing) and elidex-shell (table_track_tests) use whole-pixel positions and
sizes. The PR's test run decides.

## §6. Cost

Let p_k be the number of passes of container k's search: 1 probe, t_k trial passes and 1 final pass; for an empty
outcome 2 (probe and placing pass); with a cut-off, 2 more (§5.4). Container 1 is the
outermost; the innermost content is container d's children.

**Trial passes (derived from fill.rs).** Each trial pass sets `high` or `low` to the midpoint, so the interval
W = high − low halves exactly. Trial i (counted from 0) runs if W/2^i ≥ 1 and i < 10, so
t = min(10, ⌊log₂ W⌋ + 1). If W ≥ 512 then t = 10 and p = 12. With no `max-height` and no monolithic child,
low = total/count and high = total.

**Today.** Every layout of container k runs its full search, and each of its p_k passes lays out container
k + 1 at least once. So container k + 1 is laid out at least Π_{j≤k} p_j times, and the innermost content
Π_k p_k times. With p = 12 this is **12^d**.

**With the memo.** Let a_k be the number of times one search of container k lays out container k + 1, and f_k the
number of times its last pass does. A miss lays container k + 1 out a_k times and a hit f_k times, so inside one
layout of container 1:

- n(1) = 1. Container 1 has no enclosing scope and always searches.
- If container k's search is remembered and its key is the same in every enclosing pass, then
  **n(k+1) = a_k + f_k · (n(k) − 1)**. The cost is linear in depth when f_k = 1, and grows by the factor f_k per
  level otherwise.

**The conditions for linear cost:**

1. No nested container's block size depends on the enclosing trial height (PM 2723 A3-1), so that each nested key is
   the same in every enclosing pass (auto heights, fixed lengths).
2. Each pass lays the next level out exactly once (PM 2730): a_k = p_k and f_k = 1.
3. No search contains a cut-off (§5.4).

Then n(k) = 1 + Σ_{j<k} (p_j − 1), and the innermost content is laid out p_d + n(d) − 1 =
**1 + Σ_{k=1..d} (p_k − 1)** times. With p = 12 this is **11·d + 1**: 12 at depth 1, 34 at depth 3 (against 1728), 45
at depth 4 (against 20 736).

A container that is the first child of its parent's columns meets condition 2 (§7, N(d)). One that follows a sibling
may not: when it overflows the column, the fill breaks before it and lays it out again at the top of the next column.
Where that happens in a trial pass only, f_k stays 1 and each such trial adds one replay (case M3 (a)).
A formatter between two levels that lays its item out more than once (flex, grid, table cells, the frame probe of a
scroll container) breaks condition 2 as well. That factor exists without any multicol, so the slot below does not take
it (E2). Its receivers (PM 2737):

- The layouts that flex, grid and tables run to measure an item's or a cell's width:
  `#11-intrinsic-contribution-producer` (PR 5, PR 4 and PR 2 of docs/plans/2026-12-intrinsic-contribution-producer.md).
- The second layout of a table cell: `#11-nested-table-cells-laid-out-twice`.
- The second layout of a flex item whose cross size is auto (the cross-size probe, then the placing layout, both in
  flex algo.rs) and of a grid item (`row_contributions`, then the placing layout in grid position.rs):
  `#11-nested-flex-grid-items-laid-out-twice` (Owner Layout).
- A scroll container's frame probe needs none: a layout that already has `scroll_limits.measuring` does not run it
  again (`dispatch_layout_child`), so its factor grows with the depth and does not double per level (§9 of the intrinsic
  plan).

**Outside the conditions the cost is exponential in depth.** All three shapes go to
`#11-multicol-nested-balance-residual-cost` (Owner Layout, Re-eval 2027-03-31; PM 2730). The narrowed
`#11-multicol-nested-balance-exponential` is the case of the conditions, which this PR closes.

- **Percentage `height` or `max-height`** (condition 1). A nested container's percentage resolves against its column's
  block-axis basis, which `build_column_input` sets to the enclosing trial height (§4), and `layout_multicol`
  derives `max_block_size` and `definite_height` from it. Its key then differs in every enclosing trial pass, and
  the result really depends on that height, so no key can reuse it. That level searches once per enclosing pass.
  With the declaration at every level the cost stays about 12^d.
- **Re-placement at a column break** (condition 2). When the final pass itself lays the next level out twice, f_k = 2,
  and every replay does so too, with equal keys and no search. The review's shape, at every level: `height: 100px`,
  children [100px block, next container]. The total is 200 and low = high = 100, so there is no trial. The probe lays
  the next container out once; the final pass lays it out after the block, overflows, breaks before it and lays it
  out again. So a = 3, f = 2 and n(k+1) = 2n(k) + 1, that is n(k) = 2^k − 1, against 3^(k−1) without the memo (case
  M8).
- **A search cut off at the column cap** (condition 3). It is not remembered, and neither is any search around it, so
  each of them searches on every layout, at p + 2 passes. The levels below the cut-off still reuse. For a chain with
  a cut-off at the bottom this is above today's cost, (p + 2)^d against p^d; it needs more than 1000 overflow columns
  in the cut container, and PM 2729 (O5) accepts what remains.

Bookkeeping per layout of a balanced container: one marker query (at most d markers), one O(1) version read and
a linear scan of its entries (one per distinct key). Per cut-off: one query over the open markers. Per
outermost search: one query to remove the memos.

## §7. Tests

Every existing multicol test is a regression test: the 72 `#[test]` functions under
crates/layout/elidex-layout-multicol/src/tests (verified 2026-12-23 at 9e06a7d52 via `git grep -c '#\[test\]'`:
box_fragment 5, fill 5, geometry 18, inline_flow 4, is_multicol 6, mid_break_flow 19, prereqs 8, spanner 7).
None is expected to move with the frame of the search (§5.9). They include P1 (a nested multicol inside a balanced
probe writes nothing to the store) and P2 (a whole nested multicol's fragments shift with the outer column). The multicol cases in elidex-layout's layout tests and
elidex-render's builder tests (fragment_walk, inline_flow) stay as they are. The PR re-reads this count at its
base.

New tests go in tests/balance_memo.rs (NEW). They use the `make_input` harness (600 × 800) and a
`layout_child` that routes multicols to `layout_multicol`, like `layout_child_nested` in prereqs.rs, and counts
dispatches of tracked entities in a test-local thread-local. A test opens a scope by inserting `BalanceSearch`
on a separate entity, and removes it at the end.

**Fixture N(d).** Containers C₁ … C_d, each `display: block; column-count: 2; column-fill: balance;
height: auto`. For k < d, C_k's children are [C_{k+1}, a block with `height: 2000px`]. C_d's child is one
block with `height: 2000px` holding a text node (`add_text_block`, so `InlineFlow` is exercised where fonts
exist). **Derived p_k = 12 at every level:** C_k's probe height is at least 2000 (no `max-height`, no
monolithic child), so low = total/2, high = total and W = total/2 ≥ 1000 ≥ 512, which gives t = 10 (§6).
**Why the counts of M1, M2 and M4 do not depend on where breaks fall:** each tracked container is child 0 of
its parent's column, and `stack_block_children` records a break candidate only after it has seen a block child
(crates/layout/elidex-layout-block/src/block/children/stack.rs:316, at 9e06a7d52), so an overflow never lays
child 0 out again in the next column (condition 2 of §6); and the innermost block does not break
internally (one short line).
Where a tracked container is not child 0 (M3 (a)), an overflow in a trial pass breaks before it and lays it out
again at the top of the next column (stack.rs:446–470), so its count depends on where breaks fall, and M3 (a)
derives it pass by pass.

| Case | Set-up | Expected (derived) |
|---|---|---|
| M1 (a) | N(4), one `layout_multicol` of C₁, memo on | Layouts of C₁…C₄: 1, 12, 23, 34 (n(k) = 1 + 11(k − 1)). Per container, from `BALANCE_EVENTS`: `Probe` 1, `Trial` 10, `Final` 1, `Replay` 0, 11, 22, 33. Dispatches of the innermost block: 45 = 11·4 + 1. After the layout, entities holding `ColumnBalanceMemo` or `BalanceSearch`: 0 |
| M1 (b) | N(3) laid out in two fresh DOMs: memo on, and with `MEMO_DISABLED` (every layout searches, as on main) | Innermost block: 34 (memo on), 1728 = 12³ (memo off). `Probe` events of C₁…C₃ with the memo off: 1, 12, 144. The snapshots of the two DOMs (below) are equal |
| M2 (change between runs: the key misses) | N(4), laid out; then the innermost block's `ComputedStyle` changes to `height: 3000px` (a style write, which bumps no version); laid out again | Run 2: `Probe` 1 per container, `Replay` 0, 11, 22, 33, innermost 45, exactly as run 1. If memos survived run 1, C₂…C₄ would show `Probe` 0 and stale heights. Snapshot after run 2 = snapshot of a fresh DOM built with 3000px and laid out once |
| M2 (b) (in-scope key and version misses) | One C (a balanced container with one 2000px block) laid out directly by the test inside a scope the test opens, with `containing.width` 300, then 200, then 300; then a second block is appended to C (a tree-version bump) and C is laid out at 300 | `Probe` for C after each layout: 1, 2, 2 (the third layout hits: `Replay` 1), then 3 after the append |
| M3 (fragmented case) | (a) Depth 2 with C₁'s children swapped to [2000px block, C₂], so C₂ follows a break in every trial pass (fragmentainer present, varying size, never split). (b) Inside a test-opened scope, C laid out with `break_token: None`, then with `break_token: Some(BreakToken { entity: C, consumed_block_size: 10.0, mode_data: None })`, then with `None` again | (a) h(C₂) ≈ 1001, so C₁'s total ≈ 3001, low ≈ 1500.5, high ≈ 3001. The first trial (mid ≈ 2250.7) fits the 2000px block in column 1, lays C₂ out at offset 2000, overflows, breaks before C₂ and lays it out again in column 2. The other 9 trials and the final pass have a height below 2000, so the block fills column 1 alone and C₂ is laid out once. Layouts of C₂: 13 (1 probe + 11 in trials + 1 final). C₂: `Probe` 1, `Replay` 12. Innermost block: 24 (12 in C₂'s search + 12 replays). Snapshot equals the `MEMO_DISABLED` run. (b) `Probe` for C: 1, 2, 2. The continuation searches and stores nothing; the third layout hits the entry from the first (`Replay` 1) |
| M4 (probe, then layout; as case 31(c) of the intrinsic plan) | Two fresh DOMs with N(3). DOM A: one layout of C₁. DOM B: a layout of C₁ with `LayoutInput { basis, containing, ..LayoutInput::probe(&env, 600.0) }` and the same width, then the same layout as A | Snapshots of A and B are equal. In both, entities holding `ColumnBalanceMemo` or `BalanceSearch` after each call: 0 |
| M5 (a) (the container's own fill is cut off; the #292 class) | Two fresh DOMs, each with one C: `column-count: 1; column-fill: balance; max-height: 10px`, 1002 children with `height: 10px`. In each, inside a test-opened scope, C is laid out at offset (0, 0), then at offset (0, 500). DOM A with the memo on, DOM B with `MEMO_DISABLED` | Total 10 020, high = min(10 020, 10) = 10 < low, so no trial runs, and the final pass at 10 needs 1002 columns and stops at 1000. For C in A, per layout: `Probe` 1, `Final` 2, `Place` 1, and `Replay` 0. After the second layout child 1002, which no final pass reaches, has content y = 500 + 1001 · 10 = 10 510; child 1001, laid out in column 1000 before the break is taken there, has y = 510. Snapshots of A and B are equal. Red without the report: the second layout is a hit and child 1002 stays at 10 010 |
| M5 (b) (PM 2730, IMP 2: a descendant's fill is cut off; the review's example) | C₁ (`column-count: 2`, balanced, auto height) with children [100px block, C₂]; C₂ (`column-count: 2`, balanced, `height: 10px`) with one child D (`column-count: 2; column-fill: auto; height: 100%`), which has 1002 children with `height: 11px`. One layout of C₁ at offset (0, 500), memo on | C₁: total 110, low 55, high 110, so 6 trials; its last pass reports the cut-off, so 1 + 6 + 1 + 2 = 10 passes. In each the 100px block goes first and C₂ is laid out once: 10 layouts of C₂, `Probe` 10, `Replay` 0. Each search of C₂ has 4 passes (no trial, since low = high = 10). D balances in C₂'s `Probe` and `Place`, with one key: `Probe` 1, `Replay` 19. D's children 1001 and 1002 have content y = 500 + 499 · 11 = 5989 and 500 + 500 · 11 = 6000, their places in D's second balanced column below C₂'s final position (500), as on main. Red without the report: C₂ has `Probe` 1 and `Replay` 7, and the two stay at 5489 and 5500. (The review's offset 0 would not show it here, because C₂'s final position is then the frame's origin) |
| M6 (unwind) | N(2) with a test `layout_child` that panics on the 13th dispatch of the innermost block (in C₁'s second pass, when C₂ holds a memo and C₁ holds the marker), run under `catch_unwind`; then the same DOM laid out again without the panic | After the unwind: entities holding `ColumnBalanceMemo` or `BalanceSearch`: 0. The second layout gives the counts of N(2): `Probe` 1 for C₁ and C₂, `Replay` 0 and 11, innermost 23 |
| M7 (a) (PM 2730, IMP 1: the frame; the review's example) | C₁ with children [8192px block, C₂]; C₂ with one 1.9999px block; both `column-count: 2`, balanced, auto height, no gap; one layout of C₁ at (0, 0), memo on and with `MEMO_DISABLED` | C₂'s total in the frame is 1.9999 (f32) at every position, low = 1, no trial. C₂: content height 1.9999, one column, `Probe` 1, `Trial` 0, `Replay` 11 (12 layouts, p = 2); innermost block 13. C₁: total 8194, low = 4097, every trial fits, height 4097 + 4097/1024 = 4101.0009765625. Snapshots of the two DOMs are equal. Red with the search at the real position: the memo returns 1.5 with two columns |
| M7 (b) (the height does not depend on the position) | C₂ of (a) alone, laid out at offset (0, 0) and at (0, 8192) | Content height 1.9999 at both. On main: 1.9999 and 1.5. One column at both, because the prerequisite PR of §5.8 makes the final pass's sum independent of the position |
| M7 (c) (an empty outcome is placed) | A balanced container with one `height: 0` block, laid out at offset (30, 500) | `Probe` 1, `Place` 1, `Trial` 0, `Final` 0. The block's content origin is (30, 500). Red without the placing pass: (0, 0) |
| M7 (d) (no scroll edges in the frame) | The container of M2 (b), laid out with `scroll_limits.y = Some(ScrollEdge::Low(0.0))`; the test's `layout_child` records `input.scroll_limits.y` | 11 dispatches of the block with `None` (probe and 10 trials), then 1 with `Some` (the final pass) |
| M8 (PM 2730, IMP 3: re-placement; the review's shape) | C₁ … C₄, each `column-count: 2; column-gap: 0; column-fill: balance; height: 100px`, children [100px block, C_{k+1}]; C₄'s second child is a 100px block, the leaf. Memo on, and with `MEMO_DISABLED` | Layouts of C₁…C₄: 1, 3, 7, 15 (n(k+1) = 2n(k) + 1), leaf 31. Per container: `Probe` 1, `Trial` 0, `Final` 1, `Replay` 0, 2, 6, 14. Memo off: 1, 3, 9, 27, leaf 81. Snapshots are equal. The case measures the shape outside condition 2 of §6; it changes when `#11-multicol-nested-balance-residual-cost` lands |

The snapshot is that of case 31 (`Held` in the elidex-layout-block and elidex-layout tests): for each entity
under C₁ (under C in M5), its children, `ComputedStyle`, `LayoutBox` and `InlineFlow`, plus `MulticolInfo` and the
fragment store's `fragments_for(entity)`. The test file defines its own copy, since the existing ones are private
to other crates' tests. Where fonts are missing (`fonts_available`), `InlineFlow` is absent on both sides; the
counts do not change.

Counts to run on main before code (not run for this memo), at whole-pixel fixtures, where the frame changes nothing:
N(3) (M1 (b)), to confirm 1728; M3 (a), to confirm 13 layouts of C₂ and 156 = 13 · 12 of the innermost block; M8, to
confirm 1, 3, 9, 27 and 81. And M7 (b), to confirm main's 1.9999 and 1.5. A different number is main's and goes to
the PM before the PR changes anything.

## §8. Edges

- **E1, percentage `max-height` or `height` on a nested container.** The container's `max_block` depends on
  the enclosing trial height, so the key differs in each enclosing pass. It searches once per distinct value,
  which is correct because its outcome depends on that height, and that level costs up to today's p per enclosing
  pass. Levels below it still reuse when they have no percentage; a percentage at every level keeps about 12^d
  (§6). Receiver: `#11-multicol-nested-balance-residual-cost`.
- **E2, the outermost container laid out several times** by another formatting context: a flex cross-size
  layout, grid item placement, table cell layout, or the scroll-frame probe of `dispatch_layout_child`. Each is a
  separate scope at the cost of §6. The factor is constant for one such container around the multicol, but it multiplies
  for each flex, grid or table level (§1). The intrinsic plan keeps all of these (its §5.3,
  "layout passes that need a box"; its §9 for the scroll-frame probe); it removes only the probe layouts made to
  measure.
- **E3, spanners.** Each segment has its own entry (first child). Spanners themselves are laid out once per
  container layout, both today and here.
- **E4, more than 1000 overflow columns**, in the container's own fill or in any fill below it. The outcome is not
  remembered (§5.4), so that container and every balanced container around it search on every layout (§6). Receiver:
  the same slot. Cases M5 (a) and (b).
- **E5, a container laid out twice in one pass.** Both layouts have the same key, so the second is a hit if the
  first was remembered, and the state is that of the second place. In a final pass this doubles the cost per level (§6, condition 2; M3 (a), M8).
- **E6, a nested container directly inside a sequential (`column-fill: auto`, definite height) container inside
  a balanced one.** The scope is the balanced ancestor's, and reuse works as in §6.

## §9. Checked at 9e06a7d52

The commands were run on 2026-12-22 (revision 1) and 2026-12-23 (revisions 2 and 3) in the worktree, whose crates are
those of 9e06a7d52.
Where a search gives 0 hits and so decides a claim, a control is listed.

- `git grep -n 'fn fill_columns_balanced\|fn probe_total_height\|fn fill_columns_sequential\|MAX_BALANCE_ITERATIONS\|MAX_OVERFLOW_COLUMNS\|fn build_column_input\|BALANCE_LIMIT' -- crates/layout/elidex-layout-multicol/src/fill.rs`
  finds all of them.
- `git grep -n 'pub fn layout_multicol\|fn layout_normal_segment\|fn position_column_fragments\|pub fn split_segments' -- crates/layout/elidex-layout-multicol/src/lib.rs`
  finds all of them.
- `git grep -n 'pub struct ColumnGeometry' -- crates/layout/elidex-layout-multicol/src/algo.rs`
  finds it, with derives `Clone, Debug` and no `PartialEq`.
- `git grep -n 'pub layout_generation\|pub is_probe\|pub no_probe\|pub fn probe\|pub fn from_input\|pub fn deeper_without_probes' -- crates/layout/elidex-layout-block/src/lib.rs`
  finds all of them; `from_input` sets `no_probe: false`. `ScrollLimits` derives `Clone, Copy, Debug, Default`,
  without `PartialEq`. `WritingModeContext` derives `PartialEq` (crates/core/elidex-plugin/src/logical.rs).
- `git grep -n 'scroll_limits' -- crates/layout ':!**/tests/**'` finds the readers named in §4: `place_axis` calls and
  `start_input` in grid position.rs, positioned/layout.rs, and `dispatch_layout_child`; the rest copy the field.
- `git grep -n 'layout_positioned_children(' -- crates/layout ':!**/tests/**'` finds the calls in block mod.rs, flex,
  table (two) and multicol lib.rs, and `finish_initial_positions`; each is under a `!is_probe` gate (read), except the
  call of `finish_initial_positions` that runs after the root's layout.
- `git grep -n 'fn content_extent' -- crates/shell/elidex-shell/src/content/scroll.rs` finds the scroll extent named
  in §10.1, PM 2737 O7. Since BX-1 (#1196) it walks the document root's flat tree, not every `LayoutBox`.
- `git diff --stat 9e06a7d52 0d1f69185` lists only crates/script/elidex-js, crates/shell/elidex-shell/src/app and
  docs/architecture/shell.md.
- `git grep -n 'layout_generation' -- crates/layout/elidex-layout-table/src/tracks.rs` finds the `RowTracks`
  field, which is stamped on row `LayoutBox`es.
- `git grep -n 'screen_generation' -- crates` finds only crates/core/elidex-ecs (the private field, its bump
  in `screen_layout_pass` and its stamp in `set_layout_box`).
- `git grep -n -w descendants_version 9e06a7d52 -- crates` finds the private field (dom/mod.rs:110), its bump in
  `advance_descendants_version` (:757) and in slot/evidence.rs:33. `rev_version` (:737) and
  `rev_version_preserving_assignment` (:742) call `advance_descendants_version`; their production callers are
  tree/mutation.rs:509 and :595, attribute.rs:324 and :326, text_data.rs:34 and :81, slot/mod.rs:109 and :126,
  slot/evidence.rs:164 and :285, template_owner.rs:141, teardown.rs:167, :172 and :223 (all under
  crates/core/elidex-ecs/src/dom), and in elidex-dom-api cssom_sheet.rs:208 and node_methods/core.rs:176.
- `git grep -n -i -P 'style_generation|render_input|rendering_input|input_version|style_version|RenderEpoch|render_generation' 9e06a7d52 -- crates`
  gives 0 hits: no rendering-input version beyond the tree counter. The control
  `git grep -c -w inclusive_descendants_version 9e06a7d52 -- crates` gives hits.
- `git grep -n '\.\.\*input' -- crates/layout/elidex-layout-block/src/block/children/stack.rs` finds the
  child-input copy that carries `fragmentainer`. stack.rs:316 records a break candidate only `if seen_block_child`;
  stack.rs:446–470 breaks at the best earlier candidate on overflow, or after the current child if there is none.
- `git grep -n 'fragmentainer\|break_token' -- crates/layout/elidex-layout-multicol/src/lib.rs` finds only
  the spanner input's `fragmentainer: None` / `break_token: None`, so `layout_multicol` reads neither from its
  input. The control: the same command on fill.rs finds hits.
- `git grep -n '!env.is_probe' -- crates/layout/elidex-layout-block/src/inline/reconcile.rs` finds the gates
  on the flow write and on `clear_inline_flows`; the module doc (lines 26 to 55) names the two ungated
  early returns.
- `git grep -n 'fn blockify_item_styles\|blockify_item_styles(dom' -- crates/layout/elidex-layout-grid/src`
  finds the definition (helpers.rs:32) and the single call (lib.rs:205). `fn adjust_display` in
  crates/css/elidex-style/src/resolve/mod.rs blockifies when the effective parent is `Flex`, `InlineFlex`, `Grid`
  or `InlineGrid`.
- `git merge-base --is-ancestor 7ab7fc96f 9e06a7d52` (BF-2) and `git merge-base --is-ancestor a289cad3c 9e06a7d52`
  (#1090) both succeed; `git log --oneline 9e06a7d52 | grep -i BX-2` finds only the BX-2 plan (#1093), not BX-2b.
- `git grep -n 'ColumnBalanceMemo\|BalanceSearch\|BalanceKey\|BalanceOutcome\|balance_search\|BALANCE_EVENTS\|MEMO_DISABLED\|report_cut_off\|cut_off' -- crates/layout`
  gives 0 hits: all are new. The control `git grep -n 'BALANCE_LIMIT' -- crates` gives hits.

## §10. Decisions

### §10.1 Decided

| # | Decision | By |
|---|---|---|
| PM 2711 | Accepted the direction, as one per-PR unit: one crate, two components, plan and `/elidex-plan-review` before code. This is the reason for a single PR (§3) | PM 2711; restated by PM 2723 A3-2 |
| PM 2720 D1 | The corrected key: first child, the container's tree version, column count / width / gap, the block bound or unbounded, writing mode (and `containing.width` in a vertical one), depth and viewport. It replaces PM 2711's key sentence. Its invalidation is amended by PM 2723 A5-2 (below) | PM 2720 |
| PM 2720 D2 | New slot `#11-multicol-fragmentation` (Owner Layout, Re-eval 2027-02-28): `layout_multicol` neither reads nor returns a break token, so a multicol does not break across pages or outer columns (§5.6). None of the open multicol slots covers it: `#11-multicol-per-fragment-graphical-effects`, `#11-paged-multicol-per-fragment-clip`, `#11-multicol-direct-inline-flow`, `#11-multicol-intrinsic-size-as-block` (ledger `project_open-defer-slots.md` and `pmo-queue.md`). Revision 1 also listed `-atomic-as-fragment` and `-midbreak-signal-converge`, which are closed | PM 2720 |
| PM 2720 D3 | Withdrawn by PM 2723 A5-1 | PM 2723 |
| PM 2723 A5-1 | D3's premise is wrong: the style pass's `adjust_display` already blockifies grid items, so `collect_grid_items`'s write is a no-op (§4). E5 and the claim in K × S are deleted, and nothing is added to the BX-2b plan | PM 2723 |
| PM 2723 A5-2 | The memo follows intrinsic plan §10.1 D5 (architect's condition 4, PM 2107): a component on the entity, invalidated by the existing rendering-input version, landing after BX-2b and BF-2; the scope stays as its lifetime bound, not as the key (§5.2, §5.3, §5.8). Not routed to the architect, since it applies an existing ruling | PM 2723 |
| PM 2723 A3-1 | The linear cost has a condition (no nested block size depends on the enclosing trial height). `#11-multicol-nested-balance-exponential` is narrowed to that case. New slot (Owner Layout, Re-eval 2027-03-31) for percentage heights, where the result depends on the trial height, so no key can reuse it (§6); renamed and widened by PM 2730 | PM 2723 |
| PM 2723 A3-2 | PM 2711 accepted one per-PR unit; the plan cites PM 2711 and not the coverage-map verdict (§3) | PM 2723 |
| PM 2723, the rest | The M3 count correction (13 / 12 / 24) and the 19 MINs of the review, with no new scope (§11) | PM 2723 |
| PM 2729 O1 | The memo reads the version's tree part now, and the scope carries what the version lacks: a style part, component writes (until `#11-ecs-component-write-capability`) and the viewport. The available size and depth are inputs of one layout call and stay key fields. **Whichever of BX-2c and this PR lands second adds BX-2c's style generation (BX-2 plan §7.3) to the key and switches from the per-entity copy to the World counter.** The copy does not move for flat-tree children reached through a `<slot>` in a shadow tree; inside a scope nothing writes the tree after BX-2b. No second version is created here | PM 2729 |
| PM 2729 O2 | D5 asks for a BX-0 census row and a place in BX-1's closed set; neither exists in code at 9e06a7d52. Whichever lands second (this PR, or BX-0 / BX-1) adds `ColumnBalanceMemo` and `BalanceSearch`; this PR names them in its description | PM 2729 |
| PM 2729 O3 | New slot `#11-multicol-balance-before-spanner` (Owner Layout, Re-eval 2027-03-31). CSS Multicol 1 §7.1 lets `column-fill` govern only content that "does not immediately precede a spanner"; `layout_normal_segment` sends `(Some(h), ColumnFill::Auto)` to the sequential path without that test (lib.rs:337–341). Pre-existing, in a branch this PR does not touch. Trigger: the next change to `layout_normal_segment` | PM 2729 |
| PM 2729 O4 | `balance-all` goes into `#11-multicol-fragmentation`: it differs from `balance` only in fragmented contexts (CSS Multicol 1 §7.1) | PM 2729 |
| PM 2729 O5 | A search with a cut-off is not remembered: accepted, because state equality (the #292 class) outweighs reuse. The remaining cost goes to `#11-multicol-nested-balance-residual-cost` | PM 2729 |
| PM 2729 O6 | The "New fragment × available width" row of docs/plans/2026-11-multicol-definite-lengths.md (§2) resumes a column group on another page. The row names `#11-multicol-fragmentation` as its prerequisite (edited on this branch) | PM 2729 |
| PM 2730, IMP 1 | The search's trial passes, the probe included, run at a fixed origin (0, 0), and only the last pass places at the real position (§5.9). The origin in the key is rejected. Where it does not hold is not worked round: PM 2737 O7 below | PM 2730 |
| PM 2730, IMP 2 | A cut-off is reported to the enclosing searches, and a search that contains one is not remembered (§5.4) | PM 2730 |
| PM 2730, IMP 3 | "Each pass lays the next level out exactly once" is a condition of the linear cost (§6); M8 measures the shape that breaks it | PM 2730 |
| PM 2730, slot | `#11-multicol-nested-balance-residual-cost` (Owner Layout, Re-eval 2027-03-31) replaces the name of PM 2723 A3-1 and collects three shapes: percentage heights, a search cut off at the column cap, re-placement at a column break | PM 2730 |
| PM 2737 O7 | **The final pass needs a prerequisite PR.** The search finds a height that fits at (0, 0), but the final pass adds at the real position, because `stack_block_children` keeps an absolute cursor. Its sum can come out above the height, and it then breaks once more than the search did. Example (derived, checked in f32): one column, two 60.35px blocks, content at y = 1000.3: 120.69999695 in the frame, 120.70001221 at 1000.3, so the second block lands in an overflow column. On main both fit. Decision: `stack_block_children` keeps its cursor relative to its own start and adds the start only where it writes a position. That is `#11-block-stack-cursor-absolute-coordinates` (Owner Layout), one PR before this one. Rejected: running the final pass in the frame and shifting the result, which also moves boxes that this layout did not write (a hidden subtree keeps its old boxes; that the scroll extent read them was a second reason until BX-1, #1196, since which `content_extent` walks the document root's flat tree and does not reach them), and accepting the regression. One corner stays: an in-flow grid item that overflows its area is placed by the edges of the real scrollport, which the frame does not have, so its extent in the final pass can differ from the trials; the nested height stays a function of the key | PM 2737 |
| PM 2744 | On hold until the umbrella for one shared mechanism is decided (§1). It withdraws PM 2711's exclusion of a general mechanism; the rest of PM 2711 stands | PM 2744 |
| PM 2737, accepted | A search with a cut-off costs more than today, (p + 2)^d against p^d, and the resolved height of a multicol at a fractional position can differ from main. A correct result comes first | PM 2737 |

### §10.2 Open

None.

## §11. Where the findings of the Codex review landed

Review of a6d67ed72 (handoff/codex-lanes/dom/gate-a6d67ed7.md). Each counterexample was checked against the code and
holds. The map of the first review (6bfff6643) is §11 of a6d67ed72; where the two revisions differ, this one holds.

| Finding | Where |
|---|---|
| IMP 1 (the start position changes the search's result) | §5.9; §1; §2 K; §4 (rounding, `scroll_limits`); §5.2 (left out: position and scroll edges); §5.4 (last pass and placing pass); M7; the remaining gap is §10.1, PM 2737 O7 |
| IMP 2 (a descendant's cut-off leaves boxes on a hit) | §5.4 (report, read, placing); §5.1 (`cut_off`); §2 W, K × W, S × W, W × C; §6 condition 3; §8 E4; M5 (b) |
| IMP 3 (re-placement doubles per level) | §6 (recurrence, condition 2); §2 C; §3.1; §8 E5; M8 |
| PM 2729 O1 to O6 | §10.1 |
