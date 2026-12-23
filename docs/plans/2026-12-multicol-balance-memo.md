# Nested balanced multicol: one search per container and key

Layout · slot `#11-multicol-nested-balance-exponential` · PM 2690 (proposal), PM 2711 (accepted: plan and
`/elidex-plan-review` before code; Re-eval-date 2027-01-31) · planning base main 9e06a7d52 · one PR, one crate
(elidex-layout-multicol)

"Read" marks a fact taken from the source at 9e06a7d52. "Derived" marks a number worked out from the code and
not run. Nothing was run for this memo. The proposal is handoff/layout/multicol-balance-proposal.md in the PM
records; §4 lists where it does not match 9e06a7d52.

## §1. Purpose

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
The search algorithm and its results do not change, so every existing multicol test is a regression test.

Not in scope:

- A general layout-result cache. Repeated layouts from table, flex and grid probes have another cause, which
  the intrinsic plan (docs/plans/2026-12-intrinsic-contribution-producer.md) removes by measuring instead of
  probing (One issue, one way; PM 2711).
- A cap on nesting depth or on trial passes. Either changes results.
- Reuse across layout runs. `layout_tree` relays the whole tree every run and has no incremental model (read:
  its comment "no incremental / staleness model"), and there is no style version to key on (§4, claim 2).

## §2. Coupled invariants

This work is edge-dense: the correctness of the key crosses fragmentation, the probe flag and persisted render
state (PM 2711).

- **K — Key completeness.** Inside one scope (S), two layouts of a container with equal keys give the same
  balance outcome. Everything the search reads that can differ between two layouts inside a scope is in the
  key (§5.2).
- **S — Scope.** A container reads or writes its memo only while an enclosing balanced search is in progress.
  No memo survives the end of the outermost search (§5.3).
- **P — Probe.** `is_probe` decides render-state writes only. A probe layout reads and writes the memo like
  any other layout; a hit runs its pass with the caller's `is_probe` (§5.5).
- **F — Fragmentation.** The fragmentainer context is not in the key, because `layout_multicol` does not read
  it. A layout that carries a break token (a continuation) neither reads nor writes the memo (§5.6).
- **W — Last writer.** A search's last pass is the last writer of every component the search writes under the
  container. A hit runs exactly that pass, so the state after a hit equals the state after a miss (§5.4).
- **C — Cost.** Each container searches once per distinct key per scope. A chain of d containers lays its
  innermost content out 1 + Σ(p_k − 1) times, where p_k is the number of passes of container k's search
  (§6).

| Pair | Required intersection |
|---|---|
| K × S | Inputs not in the key (computed style, font database, viewport) must not change inside a scope. Style is resolved before layout. The only style writes during layout are grid's `blockify_item_styles` (idempotent) and grid's probe save/restore (no net change) (read; E5). Tree edits during layout bump `inclusive_descendants_version`, which is in the key. |
| K × P | `is_probe` is not in the key, so an outer probe pass and the outer final pass share a nested container's entry. That is sound because no reader of `is_probe` changes a block extent: its readers gate the fragment-store push, the column shift, positioned layout and the `InlineFlow` write (read, §9). |
| K × F | The fragmentainer context is not in the key. The outer probe pass gives a nested container none, and each trial pass gives it one whose size is that trial's height. Because `layout_multicol` reads neither field, the outcome is the same, and leaving them out is what lets the outer passes hit. |
| K × W | The memo holds a height (or "empty"), not geometry. A hit recomputes all render state by running the final pass at the current position. A wrong key could at worst give a wrong height; it can never leave stale geometry from an earlier position. |
| K × C | Every key field that differs between outer passes costs one search per distinct value. A nested container with a percentage `max-height` gets a different key in every outer trial pass (E1). |
| S × P | An outer probe that reaches a balanced container opens and closes its own scope, and the memos written under it are removed when the scope ends. So nothing a probe writes outlives the final layout (intrinsic plan §2, C × F). |
| S × F | A continuation inside a scope neither reads nor writes. Outside a scope there is nothing to read. |
| S × W | Closing a scope removes only `ColumnBalanceMemo` and `BalanceSearch` (NEW), never render state. After a run, no entity holds either component (cases M2 and M4 check this). |
| S × C | The outermost container never hits, because no scope encloses it. Each layout of the outermost container by another formatting context (flex or table probes, the scroll-frame probe in `dispatch_layout_child`) is a new scope, which costs 1 + Σ(p_k − 1) again. |
| P × F | The continuation guard reads `break_token` only. It does not depend on `is_probe`. |
| P × W | `InlineFlow` is written only when `is_probe` is false, and cleared only then, except at the two early returns of `layout_inline_context_fragmented` (no items, no usable font), which a probe and a final pass reach alike (read: the module doc of inline/reconcile.rs). Under an outer probe, a hit therefore writes no flow and shifts none, exactly like today's search under that probe. Under the outer final pass, it writes the flows today's final pass writes. |
| P × C | Letting probes read is what makes the outer probe and trial passes (11 of 12) hit. If only non-probe layouts could read, every outer probe and trial pass would search, and the cost would stay exponential. |
| F × W | A nested container placed after an outer break (fragmentainer present) is still laid out whole. The final pass writes its geometry at its position in that outer pass, and the outer column shift moves it as today. |
| F × C | At 9e06a7d52, fragmentation adds no searches, because no multicol is split. When multicol fragmentation exists, each continuation costs a full search (§10 D2). |
| W × C | A hit costs exactly one pass: the final pass, or the probe pass for an empty outcome. That is the pass the miss path ends with, so no extra pass is spent on writing. |

## §3. Spec coverage map

The skeleton is from `.claude/tools/webref coverage-map`, and the quoted prose is from `.claude/tools/webref body`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS MULTICOL 1 §7 Filling Columns | balanced columns "minimize variations in column height"; method unspecified | balanced; sequential (untouched) | `fill_columns_balanced` | ✓ | yes |
| CSS MULTICOL 1 §7.1 Column Balancing: the column-fill property | `balance`: "Balance content equally between columns, as far as possible" | `balance`, and auto height, which balances; `auto` with a definite height is sequential and untouched; `balance-all` is not parsed (pre-existing, untouched) | `layout_normal_segment` → `fill_columns_balanced` | ✗ | yes |
| CSS MULTICOL 1 §3.4 The Pseudo-algorithm | used column count and width | the geometry in the key | `compute_column_geometry` | ✓ | yes |
| CSS MULTICOL 1 §8.2 Pagination and Overflow Outside Multicol Containers | overflow columns; they "can affect the height" | uncapped final pass (`u32::MAX`), replayed by a hit | `fill_columns_sequential` | ✓ | yes |
| CSS MULTICOL 1 §6.1 Spanning An Element Across Columns: the column-span property | segments between spanners | one memo entry per segment | `split_segments` | ✓ | yes |
| CSS BREAK 3 §2.2 Nested Fragmentation Flows | a multicol broken across pages "generates a new row of columns" | not implemented at 9e06a7d52 (§4 claim 3); the continuation guard | `fill_columns_balanced` guard | ✗ | yes |
| CSS BREAK 3 §5.1 Breaking into Varying-size Fragmentainers | fragmentainer size may differ per fragment | the reason a continuation is not a function of the key | guard (§5.6) | ✗ | no |

**Breadth**: K=2 specs, M=7 entries (verified 2026-12-22 by `.claude/tools/webref coverage-map`). **Split decision**: single PR (the coverage-map verdict is "ok").

### §3.1 User-input touch audit

- Page CSS controls the nesting depth, `column-count`, `column-width`, `column-fill`, heights and
  `max-height`, so it controls both the cost and the key. The change makes the cost linear in depth (§6)
  without changing any result.
- Adjacent pre-existing code: `MAX_OVERFLOW_COLUMNS` (1000) bounds the final pass, both today and on a hit;
  `MAX_LAYOUT_DEPTH` (1000) bounds nesting. Exposure: lower (exponential to linear); no new input reaches the
  engine.

## §4. What 9e06a7d52 has, and where the proposal differs

| Proposal claim | At 9e06a7d52 (read) | Consequence here |
|---|---|---|
| 1. The key reads "the layout generation of the pass", which `RowTracks` and others already carry | `LayoutInput`'s `layout_generation` is the paged-media page number: "0 = non-paged, always visible" (crates/layout/elidex-layout-block/src/lib.rs). `RowTracks` (crates/layout/elidex-layout-table/src/tracks.rs), `LayoutBox`, `InlineFlow::single` and `EmptyContainerParams` carry the same value, so per-page painting can gate on it. It is the same in every screen layout. The only per-pass counter is `screen_generation` on `EcsDom` (crates/core/elidex-ecs/src/dom/geometry.rs, bumped in `screen_layout_pass`), which is private and only for screen passes: paged layout does not bump it | **Wrong.** No layout generation distinguishes passes. The key leaves `layout_generation` out (§5.2), and validity comes from the scope (§5.3), not from a generation |
| 2. The key holds "the DOM/style versions of the subtree" | DOM: `inclusive_descendants_version` (crates/core/elidex-ecs/src/dom/mod.rs) is public, per entity, and bumped up the ancestor chain by tree mutation, text changes and attribute changes. Style: no version counter exists (`git grep -n -i 'style_version\|styleversion\|style_generation'` gives 0 hits under crates/; the control `git grep -n 'inclusive_descendants_version'` gives hits). `LinkStylesheet.version` exists only for one linked sheet | **Half wrong.** The DOM version is in the key. There is no style version, so a memo cannot outlive the time in which style is immutable. That time is the scope (§5.3) |
| 3. The key holds "the fragmentainer context", and a container split across outer columns has a different key per fragment and gets no reuse | Every child of an outer column inherits that column's `fragmentainer` (crates/layout/elidex-layout-block/src/block/children/stack.rs builds the child input with `..*input`), whether or not the child splits. In each trial pass its `available_block_size` is that trial's height, and in the probe pass it is absent. `layout_multicol` reads neither `input.fragmentainer` nor `input.break_token`, and returns `lb.into()`, whose break token is `None` (`From<LayoutBox> for LayoutOutcome`). So no multicol is split at 9e06a7d52: the outer column treats it as unbreakable | **Wrong twice.** Keying on the context would make every nested lookup miss and leave the cost at 12^d. Being "split" never happens. The key leaves the context out, and a continuation guard covers decision 6 (§5.6). The missing fragmentation is a spec gap (§3, CSS Break 3 §2.2), §10 D2 |
| 4. 12 passes: probe, up to 10 trial passes, final pass | Read as stated. The trial loop also stops when `high − low < 1.0` | **Right**, as an upper bound: p_k = 12 exactly when the initial interval is at least 512 (§6) |
| 5. "the definitive pass still lays out and writes every child" | Right when the search resolves a height. When `total_height <= 0`, the search returns after the probe pass with no final pass | **Incomplete.** A hit replays the search's last pass, which is the probe pass for an empty outcome (§5.4) |
| 6. The axis "persisted inline flows the definitive pass overwrites" | A probe does not write `InlineFlow`, and clears it only at the two early returns (no items, no usable font) that do not depend on `is_probe`: the write and `clear_inline_flows` are gated on `!env.is_probe` in inline/reconcile.rs (the PR#316 R2/R3 guards). The doc of `fill_columns_balanced`, which says the probe "persists a generation-0 `InlineFlow`" that the final pass overwrites, is stale | **Stale premise.** The final pass of a non-probe layout is the only flow writer, and a hit runs it (W). This PR rewrites that doc paragraph |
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
  `basis` and `containing`.
- The only rounding under crates/layout is the column count's `floor` in algo.rs (verified via
  `git grep -n -P '\.(round|floor|ceil)\(\)' -- crates/layout ':!**/tests/**'`, 2 hits, both in algo.rs). So
  the resolved height does not depend on the container's offset.
- Nothing on the layout path catches an unwind (`git grep -n catch_unwind -- crates` hits elidex-ecs slot
  mutation, its tests and parser tests only).

## §5. Design

### §5.1 Where the component lives

`ColumnBalanceMemo` (NEW) and the marker `BalanceSearch` (NEW) are `pub(crate)` components defined in a new
module, crates/layout/elidex-layout-multicol/src/memo.rs (NEW).

- They are per-entity state that is `Send + Sync` and holds no per-VM identity handle, so by the
  Side-store→component rule the state is a component on the container entity, not a map keyed by entity.
- Only `fill_columns_balanced` writes or reads them, so no other crate needs the types. elidex-plugin holds
  types that several crates read (`LayoutBox`, `MulticolInfo`, which render reads). elidex-ecs holds DOM state
  and render state that crosses crates (`InlineFlow`, `ColumnFlowSlice`). Putting a private memo in either
  would widen a shared surface for one reader.
- They are the first component types private to a layout crate (all existing components live in elidex-ecs or
  elidex-plugin, read). A hecs component needs no registration, so nothing outside the crate changes.

| OO layout idiom [contrast] | ECS form here |
|---|---|
| A cached balance height as a field of a multicol layout object | `ColumnBalanceMemo` on the container entity |
| Invalidation by dirty bits propagated up a layout tree | Comparing the key (with the DOM version counter); lifetime bounded by a marker query |
| A "currently balancing" flag on a context object passed down | The `BalanceSearch` marker component; the scope test is a query for any entity holding it |

### §5.2 The key

`BalanceKey` (NEW), compared field by field (`PartialEq`; f32 fields compare exactly, and a NaN never
compares equal, so it can only miss):

| Field | Source | Why it is in the key |
|---|---|---|
| `first_child: Entity` | `children[0]` of the segment | Identifies the segment. A container with spanners searches once per segment (§3, §6.1) |
| `dom_version: u64` | `dom.inclusive_descendants_version(container)` | A tree, text or attribute edit in the subtree during a scope (for example a table wrapper inserted by `wrap_misparented_table_parts` in `dispatch_inner`) changes children and content |
| `geometry: ColumnGeometry` | `env.geom`: count, width, gap | Column count and width decide every trial pass. The gap is not read by the search; it stays because it is part of the same value, constant for a given width, so it costs no hit. `ColumnGeometry` gains `PartialEq` |
| `max_block: Option<f32>` | the `max_height` argument; `None` = unbounded | The search's upper bound: `min(definite, max-block-size)` or `max-block-size` alone (`layout_normal_segment`) |
| `writing_mode: WritingModeContext` | `env.col_ctx.wm` | Selects the block axis of every pass. It is constant inside a scope (style is immutable there), so it adds no miss |
| `vertical_inline_containing: Option<f32>` | `env.input.containing.width` when the writing mode is vertical, else `None` | `build_column_input` and `probe_total_height` read it only in a vertical writing mode |
| `depth: u32` | `env.input.depth` | `MAX_LAYOUT_DEPTH` cut-offs below depend on it |
| `viewport: Option<Size>` | `env.input.viewport` | Read by the passes (fixed containing block). It is constant inside a scope, so it adds no miss |

Left out, each with its reason:

- **`fragmentainer`, `break_token`:** `layout_multicol` reads neither (§4, claim 3). A continuation is excluded
  by the guard (§5.6), not by the key.
- **`layout_generation`:** it is a page number (§4, claim 1). It feeds only the stamps on `LayoutBox` and
  `InlineFlow`, never a size. The scroll-frame probe in `dispatch_layout_child` sets it to 0 while the real
  layout keeps the page number, so keying on it would cost one search per scroll container on the path.
- **`is_probe`:** it gates writes only (P).
- **`scroll_limits`:** its readers place out-of-flow boxes (positioned/layout.rs, grid position.rs) and decide
  whether a scroll container takes its frame probe. They never change an in-flow block extent. It also has no
  `PartialEq`.
- **`offset`, `float_ctx`:** the height does not depend on position (no rounding, §4), and each column
  establishes its own block formatting context with `float_ctx: None`.
- **`font_db`:** one per run.
- **Computed style:** no version exists (§4, claim 2), and style does not change inside a scope (K × S).

The key is computed from values `layout_multicol` already holds, plus one O(1) version read.

### §5.3 How the key is invalidated: the scope

A memo is valid only while the balanced search during which it was written is enclosed by a search that is
still running. Inside that time, layout is the only code that runs on the `EcsDom`: layout holds `&mut EcsDom`
and is single-threaded. So DOM and style can change only through the layout writes named in K × S.

1. On entry, `fill_columns_balanced` asks whether any entity holds `BalanceSearch` (a query; at most one
   marker per container being searched, so at most d markers). If one does, a scope is open.
2. If the scope is open and the layout is not a continuation, it looks up `BalanceKey` in its own
   `ColumnBalanceMemo` entries. On a hit it replays (§5.4) and returns.
3. Otherwise it inserts `BalanceSearch` on its own entity, runs today's search unchanged (`balance_search`
   (NEW), the current body), then removes its marker.
4. If a scope was open at step 1 and the layout is not a continuation, it appends `(key, outcome)` to its memo.
   Entries are a `Vec`, one per distinct key in the scope, so keys that alternate never search twice.
5. If no entity holds `BalanceSearch` after step 3, the outermost search has ended: it removes every
   `ColumnBalanceMemo` (one query, then `remove_one` per entity).

So invalidation has two parts. Inside a scope, the key decides. Across scopes, no memo exists. A change
between two layout runs (style, viewport, DOM) therefore can never meet a memo written before it. Early
returns (`children.is_empty()`, `total_height <= 0`) sit inside step 3, so the marker never leaks on a normal
return.

Unwinding: a panic that unwound out of a search would leave a marker, and a later run would see a scope open.
Nothing on the layout path catches an unwind (§4), so no later layout reaches that `EcsDom`. If a change ever
catches unwinds around layout, its handler must remove both components. This is stated as a precondition of S
in the module doc of memo.rs (NEW).

### §5.4 What a hit does

`BalanceOutcome` (NEW) is `Resolved(f32)` or `Empty`.

- **`Resolved(h)`:** a hit runs `fill_columns_sequential(dom, children, env, h, u32::MAX, false)` and returns
  `(fragments, h)`. This is exactly the final pass of the search, at the remembered height. The caller then
  runs `position_column_fragments` with the caller's `is_probe` as today.
- **`Empty`:** a hit runs `probe_total_height` (the only pass that search made, so its `LayoutBox` writes are
  the same) and returns `(Vec::new(), 0.0)`.

Why the state equals a miss's (W): the search's last pass lays out the full child set, uncapped up to
`MAX_OVERFLOW_COLUMNS`, while the trial passes lay out a prefix capped at `count + 1` columns. So every entity a
trial pass writes is written again by the last pass. The fragment store, the column shift and `InlineFlow` are
written only when `is_probe` is false, and the trial passes run with `probe = true`. The one exception is
the same as today's: a child past 1000 overflow columns is not laid out by the last pass, on either path.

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
- When multicol gains fragmentation (§10 D2), its plan puts the fragment's consumed size in the key or keeps
  this guard. The guard is the line that keeps K true until then.

### §5.7 Changes

| Path | Change |
|---|---|
| crates/layout/elidex-layout-multicol/src/memo.rs (NEW) | `ColumnBalanceMemo` (NEW), `BalanceSearch` (NEW), `BalanceKey` (NEW), `BalanceOutcome` (NEW), and the functions `scope_open` (NEW), `lookup` (NEW), `remember` (NEW), `close_scope_if_outermost` (NEW) |
| crates/layout/elidex-layout-multicol/src/fill.rs (532 lines) | `fill_columns_balanced` does steps 1 to 5 around `balance_search` (NEW, today's body moved). Two `#[cfg(test)]` thread-locals beside `BALANCE_LIMIT`: `BALANCE_EVENTS` (NEW), recording `(Entity, BalancePass)` for `Probe`, `Trial`, `Final` and `Replay`, and `MEMO_DISABLED` (NEW). The stale doc paragraph is rewritten (§4, claim 6) |
| crates/layout/elidex-layout-multicol/src/algo.rs | `ColumnGeometry` derives `PartialEq` |
| crates/layout/elidex-layout-multicol/src/lib.rs (676 lines) | `mod memo;` |
| crates/layout/elidex-layout-multicol/src/tests/mod.rs | `mod balance_memo;` |
| crates/layout/elidex-layout-multicol/src/tests/balance_memo.rs (NEW) | cases M1 to M4 (§7) |

No file reaches 1000 lines, so no prerequisite split is needed. No other crate changes.

## §6. Cost

Let p_k be the number of passes of container k's search: 1 probe, t_k trial passes and 1 final pass, or 1 for
an empty outcome. Container 1 is the outermost; the innermost content is container d's children.

**Trial passes (derived from fill.rs).** Each trial pass sets `high` or `low` to the midpoint, so the interval
W = high − low halves exactly. Trial i (counted from 0) runs if W/2^i ≥ 1 and i < 10, so
t = min(10, ⌊log₂ W⌋ + 1). If W ≥ 512 then t = 10 and p = 12. With no `max-height` and no monolithic child,
low = total/count and high = total.

**Today.** Every layout of container k runs its full search, and each of its p_k passes lays out container
k + 1 once. So container k + 1 is laid out Π_{j≤k} p_j times, and the innermost content Π_k p_k times. With
p = 12 this is **12^d**.

**With the memo**, inside one layout of container 1 and with each nested key the same in every enclosing pass
(auto heights):

- n(1) = 1. Container 1 has no enclosing scope and always searches.
- Container k is laid out n(k) times. The first layout misses and searches (p_k passes); each later layout
  hits and runs 1 pass. Container k + 1 is laid out once per pass of container k:
  n(k+1) = p_k + (n(k) − 1).
- So n(k) = 1 + Σ_{j<k} (p_j − 1), and the innermost content is laid out
  p_d + n(d) − 1 = **1 + Σ_{k=1..d} (p_k − 1)** times.

With p = 12 this is **11·d + 1**: 12 at depth 1, 34 at depth 3 (against 1728), 45 at depth 4 (against 20 736).
The first pass at each level is cold and searches; the other 11 passes of that level's search, and every later
layout of that level, find the key.

Bookkeeping per layout of a balanced container: one marker query (at most d markers), one O(1) version read and
a linear scan of its entries (one per distinct key). Per outermost search: one query to remove the memos.

## §7. Tests

Every existing multicol test is a regression test: the 72 `#[test]` functions under
crates/layout/elidex-layout-multicol/src/tests (verified 2026-12-22 via `git grep -c '#\[test\]'`: box_fragment
5, fill 5, geometry 18, inline_flow 4, is_multicol 6, mid_break_flow 19, prereqs 8, spanner 7). They include P1
(a nested multicol inside a balanced probe writes nothing to the store) and P2 (a whole nested multicol's
fragments shift with the outer column). The multicol cases in elidex-layout's layout tests and elidex-render's
builder tests (fragment_walk, inline_flow) stay as they are.

New tests go in tests/balance_memo.rs (NEW). They use the `make_input` harness (600 × 800) and a
`layout_child` that routes multicols to `layout_multicol`, like `layout_child_nested` in prereqs.rs, and counts
dispatches of tracked entities in a test-local thread-local.

**Fixture N(d).** Containers C₁ … C_d, each `display: block; column-count: 2; column-fill: balance;
height: auto`. For k < d, C_k's children are [C_{k+1}, a block with `height: 2000px`]. C_d's child is one
block with `height: 2000px` holding a text node (`add_text_block`, so `InlineFlow` is exercised where fonts
exist). **Derived p_k = 12 at every level:** C_k's probe height is at least 2000 (no `max-height`, no
monolithic child), so low = total/2, high = total and W = total/2 ≥ 1000 ≥ 512, which gives t = 10 (§6).
The counts below depend only on this, not on where breaks fall or on fonts.

| Case | Set-up | Expected (derived) |
|---|---|---|
| M1 (a) | N(4), one `layout_multicol` of C₁, memo on | Layouts of C₁…C₄: 1, 12, 23, 34 (n(k) = 1 + 11(k − 1)). Per container, from `BALANCE_EVENTS`: `Probe` 1, `Trial` 10, `Final` 1, `Replay` 0, 11, 22, 33. Dispatches of the innermost block: 45 = 11·4 + 1. After the layout, entities holding `ColumnBalanceMemo` or `BalanceSearch`: 0 |
| M1 (b) | N(3) laid out twice in two fresh DOMs: memo on, then with `MEMO_DISABLED` | Innermost block: 34 (memo on), 1728 = 12³ (memo off, which is main's path). `Probe` events of C₁…C₃ with the memo off: 1, 12, 144. The snapshots of the two DOMs (below) are equal |
| M2 (change between runs: the key misses) | N(4), laid out; then the innermost block's `ComputedStyle` changes to `height: 3000px` (a style write, which bumps no DOM version); laid out again | Run 2: `Probe` 1 per container, `Replay` 0, 11, 22, 33, innermost 45, exactly as run 1. If memos survived run 1, C₂…C₄ would show `Probe` 0 and stale heights. Snapshot after run 2 = snapshot of a fresh DOM built with 3000px and laid out once |
| M2 (b) (in-scope key and version misses) | One C (a balanced container with one 2000px block) laid out directly by the test inside a scope the test opens (a `BalanceSearch` on a separate entity), with `containing.width` 300, then 200, then 300; then a second block is appended to C (a DOM version bump) and C is laid out at 300 | `Probe` for C after each layout: 1, 2, 2 (the third layout hits: `Replay` 1), then 3 after the append |
| M3 (fragmented case) | (a) Depth 2 with C₁'s children swapped to [2000px block, C₂], so C₂ follows a break in every trial pass (fragmentainer present, varying size, never split). (b) Inside a test-opened scope, C laid out with `break_token: None`, then with `break_token: Some(BreakToken { entity: C, consumed_block_size: 10.0, mode_data: None })`, then with `None` again | (a) Layouts of C₂: 12. C₂: `Probe` 1, `Replay` 11. Innermost block: 23 = 11·2 + 1. Snapshot equals the `MEMO_DISABLED` run. (b) `Probe` for C: 1, 2, 2. The continuation searches and stores nothing; the third layout hits the entry from the first (`Replay` 1) |
| M4 (probe, then layout; as case 31(c) of the intrinsic plan) | Two fresh DOMs with N(3). DOM A: one layout of C₁. DOM B: a layout of C₁ with `LayoutInput { basis, containing, ..LayoutInput::probe(&env, 600.0) }` and the same width, then the same layout as A | Snapshots of A and B are equal. In both, entities holding `ColumnBalanceMemo` or `BalanceSearch` after each call: 0 |

The snapshot is that of case 31 (`Held` in the elidex-layout-block and elidex-layout tests): for each entity
under C₁, its children, `ComputedStyle`, `LayoutBox` and `InlineFlow`, plus `MulticolInfo` and the fragment
store's `fragments_for(entity)`. The test file defines its own copy, since the existing ones are private to
other crates' tests. Where fonts are missing (`fonts_available`), `InlineFlow` is absent on both sides; the
counts do not change.

Count to run on main before code (not run for this memo): M1 (b) with the memo off, to confirm 1728 on main's
code path. A different number is main's and goes to the PM before the PR changes anything.

## §8. Edges

- **E1, percentage `max-height` or `height` on a nested container.** The container's `max_block` depends on
  the enclosing trial height, so the key differs in each enclosing pass. It searches once per distinct value,
  which is correct, and that level costs up to today's p per enclosing pass. Levels below it still reuse.
- **E2, the outermost container laid out several times** by flex, grid or table probes or the scroll-frame
  probe. Each is a separate scope at 1 + Σ(p_k − 1). The intrinsic plan removes those repeats (§1).
- **E3, spanners.** Each segment has its own entry (first child). Spanners themselves are laid out once per
  container layout, both today and here.
- **E4, more than 1000 overflow columns.** Both paths leave the same children unlaid by the last pass (§5.4).
- **E5, grid's style write.** `blockify_item_styles` writes a grid item's blockified `display` at the start
  of `layout_grid` (crates/layout/elidex-layout-grid/src/lib.rs), before the items are laid out. A measure
  that reaches a grid item before that grid's first layout in a scope (for example the fit of an
  `inline-block` around the grid) reads the specified `display`; later measures read the blockified one. The
  memo replays the first search of the enclosing container, while today the last search wins. The two differ
  only if that item's measure differs between its specified and blockified `display`. BX-2b removes the
  write (the grid helpers' doc, and the intrinsic plan §5.3). §10 D3.
- **E6, a nested container directly inside a sequential (`column-fill: auto`, definite height) container inside
  a balanced one.** The scope is the balanced ancestor's, and reuse works as in §6.

## §9. Checked at 9e06a7d52

The commands were run on 2026-12-22 in the worktree at 9e06a7d52. Where a search gives 0 hits and so decides
a claim, a control is listed.

- `git grep -n 'fn fill_columns_balanced\|fn probe_total_height\|fn fill_columns_sequential\|MAX_BALANCE_ITERATIONS\|MAX_OVERFLOW_COLUMNS\|fn build_column_input\|BALANCE_LIMIT' -- crates/layout/elidex-layout-multicol/src/fill.rs`
  finds all of them.
- `git grep -n 'pub fn layout_multicol\|fn layout_normal_segment\|fn position_column_fragments\|pub fn split_segments' -- crates/layout/elidex-layout-multicol/src/lib.rs`
  finds all of them.
- `git grep -n 'pub struct ColumnGeometry' -- crates/layout/elidex-layout-multicol/src/algo.rs`
  finds it, with derives `Clone, Debug` and no `PartialEq`.
- `git grep -n 'pub layout_generation\|pub is_probe\|pub no_probe\|pub fn probe\|pub fn from_input\|pub fn deeper_without_probes' -- crates/layout/elidex-layout-block/src/lib.rs`
  finds all of them. `ScrollLimits` derives `Clone, Copy, Debug, Default`, without `PartialEq`.
  `WritingModeContext` derives `PartialEq` (crates/core/elidex-plugin/src/logical.rs).
- `git grep -n 'layout_generation' -- crates/layout/elidex-layout-table/src/tracks.rs` finds the `RowTracks`
  field, which is stamped on row `LayoutBox`es.
- `git grep -n 'screen_generation' -- crates` finds only crates/core/elidex-ecs (the private field, its bump
  in `screen_layout_pass` and its stamp in `set_layout_box`).
- `git grep -n 'pub fn inclusive_descendants_version\|pub fn rev_version' -- crates/core/elidex-ecs/src/dom/mod.rs`
  finds both, and `git grep -n 'self.rev_version(parent)' -- crates/core/elidex-ecs/src/dom/tree/mutation.rs`
  finds the tree-mutation bump.
- `git grep -n -i 'style_version\|styleversion\|style_generation\|StyleGeneration' -- crates` gives 0 hits.
  The control `git grep -n 'inclusive_descendants_version' -- crates` gives hits.
- `git grep -n '\.\.\*input' -- crates/layout/elidex-layout-block/src/block/children/stack.rs` finds the
  child-input copy that carries `fragmentainer`.
- `git grep -n 'fragmentainer\|break_token' -- crates/layout/elidex-layout-multicol/src/lib.rs` finds only
  the spanner input's `fragmentainer: None` / `break_token: None`, so `layout_multicol` reads neither from its
  input. The control: the same command on fill.rs finds hits.
- `git grep -n '!env.is_probe' -- crates/layout/elidex-layout-block/src/inline/reconcile.rs` finds the gates
  on the flow write and on `clear_inline_flows`; the module doc (lines 26 to 55) names the two ungated
  early returns.
- `git grep -n 'fn blockify_item_styles\|blockify_item_styles(dom' -- crates/layout/elidex-layout-grid/src`
  finds the definition (helpers.rs) and the single call (lib.rs).
- `git grep -n 'ColumnBalanceMemo\|BalanceSearch\|BalanceKey\|BalanceOutcome\|balance_search\|BALANCE_EVENTS\|MEMO_DISABLED' -- crates`
  gives 0 hits: all are new. The control `git grep -n 'BALANCE_LIMIT' -- crates` gives hits.

## §10. Open decisions

| # | Question | Recommendation | Why it is the PM's |
|---|---|---|---|
| D1 | PM 2711 accepted a key that holds "the fragmentainer context", "the layout generation" and the subtree's "DOM/style versions". This plan leaves out the fragmentainer context and the layout generation, and replaces the style version with the scope lifetime (§4, claims 1 to 3; §5.2, §5.3) | Accept the corrected key. With the context in the key every nested lookup misses (the cost stays 12^d). The layout generation is a page number. There is no style version, so a memo that outlived a scope would be unsound after a restyle | It changes the wording of an accepted decision |
| D2 | No multicol is fragmented at 9e06a7d52, while CSS Break 3 §2.2 has a multicol broken across pages produce a new row of columns, and CSS Multicol 1 §7.1 balances only the last fragment in fragmented contexts. None of the multicol slots in the PM records covers it (`-per-fragment-graphical-effects`, `-atomic-as-fragment`, `-direct-inline-flow`, `-midbreak-signal-converge`, `-intrinsic-size-as-block`) | Register a slot (owner Layout) for multicol fragmentation. Its plan decides whether the continuation guard of §5.6 stays or the key gains the fragment's consumed size | It would be a new slot, outside this one |
| D3 | E5: with the memo, a grid item measured before that grid's first layout in a scope can decide a nested container's remembered height, where today the last search decides it | Accept, with BX-2b as the receiver (BX-2b removes the style write from layout). The difference needs a measure before the grid's first layout and an item whose measure depends on its specified `display`. Today's results already depend on the same order in the outer probe pass | The proposal PM 2711 accepted says results do not change; this is the one known case where they can |
