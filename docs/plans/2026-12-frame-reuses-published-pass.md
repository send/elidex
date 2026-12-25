# A frame uses the published style and layout again

- **What**: `re_render` skips style and layout when nothing they read has changed since the published pass.
- **Base for every code cite**: `8db5b1ccc` (`origin/main`). Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Plan only. Everything here was read, not run. The one measurement on main is marked as such in §8.
- **Not in this PR**: how the display list is made (`#11-parent-display-list-holds-child-lists`), and a frame where only time moved (`#11-animation-time-only-frame-gate`, which later widens the same test).
- **Scope**: the structure review accepted this as one PR of its own, ahead of the PR that loads frames. It is a slice, not an umbrella.

## §0. What this PR decides
1. **The skip.** In `re_render` (`lib.rs`), after the focus fixup, one question is asked: does `current` of `Screen` hold? If it does, the stretch from `capture_before_change` to `finish` of `Pass` is not run. The display list is always built. Layout observations are always delivered.
2. **One test, owned by `Screen`.** No second list of inputs is made. Reads and frames both call `current`.
3. **The test also asks whether the frame's duties are done.** A synchronous layout read publishes a pass, but it does not start transitions or animations. A frame may not take that pass as its own. `Published` records whether they are done, and `current` is told whether the caller needs them (§4.1). Without this the skip is wrong.
4. **Three inputs are corrected before the skip is added** (§3.2): generated nodes removed by script, slot assignment on a damaged tree, and image pixels (compared today, never read by layout).
5. **The comparison check is on in every shell test**, for reads and frames, and replaces the environment variable `ELIDEX_VERIFY_LAYOUT`, which no task sets (§6).
6. **One PR, four commits** (§10), after the two PRs below.

**Two PRs land first.** I1 (§2) says that a pass reads no output of an earlier pass. That is not true on main, and pages are wrong today because of it. Main repairs some of these faults one frame later; a reused frame would keep them. It becomes true when both PRs have landed. This PR does not start its commit 3 before that.
- **P-text**: `dir=auto` and `:empty` do not read the text of `::before` and `::after`, and `:link` reads the `href` attribute instead of a bit that the cascade left (branch `generated-text-not-read`).
- **P-box**: a pass leaves only what it made, and layout reads no output of an earlier pass (branch `layout-reads-this-pass`, `docs/plans/2026-12-screen-layout-publication.md` on it). Six defects were read, none was run. (a) `content_extent` counts the old box of an element that has become `display: contents`. (b) `shift_descendants_inner` moves old boxes again in every pass, so equal inputs give unequal results. (c) `assign_inline_layout_boxes` takes any `LayoutBox` for that of an earlier fragment; that a page can reach this is not confirmed. (d) `find_tallest_monolithic` reads the old height of an inline child that has no box now. (e) an old `InlineFlow` is painted, and moved in every pass (§3.2). (f) an old `MulticolInfo` is painted (§3.2); that result does not change from pass to pass. How they are closed is that plan's subject.

Principles behind this: the facts stay in ECS components and are compared by query (ECS-native first); one test, one check (One issue, one way); the gaps are closed at the writer or in the row, not hidden by a repair (no reactive fix).

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `screen.rs` | `FrameDuties { Open, Done }` (NEW) | whether the work that only a frame does (transition detection, animation sync, `viewport_overflow`) is done for a pass; what a caller needs |
| `screen.rs` | `Published`, `Pass`; `current` and `begin` of `Screen`; `Inputs`; comments | `Published` and `Pass` gain `duties`, `Published` also `generated: u64`; `current` and `begin` take a `FrameDuties`, and `current` compares `generated`; row `images` projects `(width, height)`; the comments of §5 |
| `screen/check.rs` (NEW, test only) | `Observation`, `observe`, `compare` (NEW), `CHECK` (NEW), `SCREEN_PASSES` (NEW) | moved out of `screen.rs`, and the check of §6. `Observation` gains `ScreenContentExtent` and `ScreenViewport` and covers connected nodes only |
| `lib.rs` | `style_and_layout` (NEW) | the stretch, moved unchanged out of `re_render` |
| `lib.rs` | `re_render`, `ScreenRead::update_layout` | ask `current`; use the shared check |
| `pipeline.rs` | `run_initial_scripts` | its pass is published with its duties `Done` (§4.1) |
| `pipeline.rs` | `build_paged_pipeline` | removes `Published` before `prepare_print_style` writes print styles, through a one-line function in `screen.rs` |
| `animation.rs` | comment of `sync_css_animations` | cites CSS Animations §4.2 for `animation-name`; the right number is §4.1 |
| `task_turn.rs` | `RenderInputs` comment | points to `Inputs` (§7) |
| `crates/core/elidex-ecs/src/dom/mod.rs` | `TreeVersions::generated` (NEW), `EcsDom::generated_revision` (NEW) | counts verified edits of generated nodes, at the top of `advance_descendants_version` next to `authored`: that function returns early for a pending recovery and for a suppressed teardown |
| `crates/core/elidex-ecs/src/dom/slot/evidence.rs` | `invalidate_world_projections` | advances `authored` |

`Published` stays a component on the document. `style_and_layout` keeps the order of today's stretch. Its comment has the same wrong §4.2, and the move corrects it.

## §2. Invariants and where they meet
- **I1 Inputs**: every value that style or layout reads is in `Screen`, in `Inputs`, or advances a compared counter. A pass reads no output of an earlier pass, except nodes whose making advances a compared counter (table wrappers). P-text and P-box make this true.
- **I2 Duties**: a frame reuses only a pass whose frame duties are done.
- **I3 Baseline**: `BeforeChange` holds the styles of the last frame, for the nodes that frame had.
- **I4 Output**: the boxes, fragments and styles on the DOM are those of the published pass (`published_screen_generation`).
- **I5 Check**: the check fails on a stale reuse. It does not repair one, does not change what a test counts, and has no effect that a skipped pass does not have, but for the two named in §6: generated nodes are new ones, and the document's version moves.

| Pair | Where they meet | What holds | Cell |
|---|---|---|---|
| I1 × I2 | script writes, reads layout, then a frame runs with equal inputs | inputs match, the duties are `Open`, so the frame runs | F1, F2 |
| I1 × I3 | reuse, later a write | the reused frame leaves the baseline; it equals the published styles | F5 |
| I1 × I4 | script removes a generated node; an old box or old generated text is still on the DOM | `generated` catches the removal; the old output is not read (P-text, P-box) | G1, S1 to S4 |
| I1 × I5 | an input nobody listed | the check compares results, not inputs | check-on runs of C5, G1, G2 without their correction; S3, S4 |
| I2 × I3 | write, read, read again, frame | the second read is a hit and does not turn the pass into a frame's; the frame consumes the baseline | F3 |
| I2 × I4 | frame after a read pass | the frame removes `Published` in `begin`, as today | F1 |
| I2 × I5 | the check re-runs a pass on a read | the re-made `Published` keeps the `duties` of the one it replaces | K3, K4 |
| I3 × I4 | reuse with a captured baseline | neither is written | F5 |
| I3 × I5 | the check consumes a captured baseline | the next capture makes an equal one; F5 also runs with the check off | F5 |
| I4 × I5 | the check makes a new generation and new generated nodes | tests count `SCREEN_PASSES`, not generations; the comparison uses no entity of a generated node | K3, K4, G1c |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 16.2.1 | recalculate styles and update layout: inputs changed; unchanged | `re_render`, `current` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | 16.2.5, 16.2.6, 17, 22 | resize observations; focus fixup; update the user interface | none; all still run on a reused frame, the fixup before the test | ✓ | yes |
| WHATWG HTML §4.12.4 The slot element | `assign()` step 5 | assign slottables for a tree: the links agree; they do not (G2) | `invalidate_world_projections` | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | replace all 5 | the removed child is a generated node | `EcsDom::generated_revision` (NEW) | ✓ | yes |
| CSS Transitions 1 §3 Starting of transitions | style change event | before-change style is that of the previous event; no change | `style_and_layout` (NEW), `FrameDuties` (NEW) | ✓ | yes |
| CSS Animations 1 §2 CSS Animations Model | an animation starts, or its name is removed | after a layout read; no change | `FrameDuties` (NEW) | ✓ | yes |

HTML does not say how step 16.2.1 is done. It asks for the result of recalculation, and a result whose inputs have not changed is the same result. CSS Transitions 1 §3 leaves open when a style change event occurs. This engine makes one per frame. A read is not one: it keeps the baseline (`layout_reads_leave_transition_start_and_baseline_to_the_frame`).

**Breadth**: K=4 specs, M=6 rows. **Split decision**: K=4 suggests a split; this stays one PR. The rows are few, and the corrections of §3.2 are the entry condition of the skip.

### §3.1 User-input touch audit

| Input | Path | Effect on the test |
|---|---|---|
| pointer moves, press, focus | `ElementState` bits | the `states` row; runs in full |
| typing, checking, choosing an option | `FormControlState` value | not read by layout; reused, painted by the new display list |
| scrolling | scroll offset, `ScrollState` | not read by style or layout; reused, painted by the new display list |
| window resize, scale, colour scheme | `Screen` viewport and media | runs in full |

### §3.2 Census: what style and layout read
**How it was made.** (a) A scan of every component type in `get`, `query`, `satisfies`, `query_one`, `remove_one`, … `::<T>` over `crates/css`, `crates/layout` and `crates/dom/elidex-dom-compat`, tests left out. (b) Every distinct `dom.method(` call in the same places, each method then read in `crates/core/elidex-ecs`. (c) The stylesheet collectors in `crates/dom/elidex-dom-api`. (d) For each type found, every writer in `crates/`: `git grep -n 'get::<&mut T>'`, `insert_one`, `remove_one`. (e) Statics, `thread_local!`, `OnceLock` and clocks. `elidex-dom-compat` is reached only through a closure (presentational hints). The first scan missed it, so the scan by crate alone is not enough.

| Input | Read by | What covers a change |
|---|---|---|
| tree links, shadow links, node kind, tag, namespace | matching, walk, layout | tree edits → `authored_revision`; kind, tag and namespace are fixed at creation |
| `Attributes` | matching, `style` attribute, counters, hints, table, grid | the two writers in `crates/core/elidex-ecs/src/dom/attribute.rs` → revision |
| authored `TextContent` | inline layout, `<style>` text, shadow `<style>` text, hints, `:empty` | `crates/core/elidex-ecs/src/dom/text_data.rs` → revision |
| slot assignment (`ManualSlot`, `ManualNodes`, `SummarySlots`) | flat tree walk | `advance_slot_host_version` → revision; **gap G2** |
| `DocumentRoot`; `AssociatedDocument` (only stamps generated nodes) | `eligible`; the walk | compared there; adoption is a tree edit → revision |
| `ElementState` | matching | row `states`, whole value |
| `CustomElementState` | `:defined` | row `defined` |
| `FormControlState` | replaced size | row `controls`: kind and intrinsic size, the only facts read |
| `IframeData` | replaced size | row `frames` |
| `ImageData` (decoded image, drawn canvas) | replaced size, column fill | row `images`; **gap G3** |
| `LinkStylesheet` | sheet collection | row `links`: version and source |
| `ScriptingDisabled` | UA sheet choice | `scripting_disabled` |
| viewport, media, engine mode, fonts, property registry | cascade, layout | fields of `Screen` |
| `ActiveAnimations` | `apply_samples` | `eligible`: any active effect refuses |
| generated `::before`, `::after`, markers, and their text | layout; on main also `dir=auto` and `:empty`, before the pass has made them again (P-text) | made by the pass itself, and `resolve_tree` writes the text with no revision; script can remove a node: **gap G1** |
| anonymous table boxes | table fixup; matching sees them as elements (`#11-render-constructs-in-dom-tree`) | made by the pass. Making a wrapper or moving an authored node advances the revision, so that pass is not published. Moving a generated node into a wrapper that exists is a `VerifiedPseudoEdit` and moves only `generated`, which `finish` stores last |
| `ComputedStyle`, `AnimStyle`, `LayoutBox`, `ScreenViewport`, `ScreenContentExtent` (read by `content/scroll.rs` and by the display list), `InlineFlow`, `InlineText`, `InlineClientRects`, `ColumnFlowSlice`, `InColumn`, `MulticolInfo`, `ListItemMarker`, fragments | later steps of the same pass, but see "old layout output" | outputs. Box writers end the published phase. `ComputedStyle` is also written by `apply_samples` (in the pass) and by `prepare_print_style`: print can leave the phase published if its first page has no area, so `build_paged_pipeline` removes `Published` first |
| `CollectedStylesheet`, prepared slot projection and routes; UA sheets, system font list | collection, flat tree, cascade, shaping | caches of rows above; fixed for the process, inner locks only memoise |
| `Unloading`, `Destroyed` (markers on the Document that a later PR adds) | neither style nor layout | no row is needed |

**Inputs that change without a write:**

| Source | Finding |
|---|---|
| time | `has_active` (`crates/css/elidex-css-anim/src/engine.rs`) is "the transition or animation list is not empty". A delayed, paused or running effect is in it. A finished animation stays in it only with fill `forwards` or `both`. A finished transition leaves it once its end event is recorded. So time can change no value while the test holds. No clock is read elsewhere in style or layout |
| scroll, caret | not read. Sticky and fixed boxes are laid out without the scroll offset. Both are arguments of the display list builder |
| fonts | one database for the process, read once; a replaced database is another `Arc` |
| image decoding, canvas drawing | arrive as an `ImageData` write; the size is compared |
| child document size | not read. A frame's box comes from `IframeData`, never from the child page. A child has its own `EcsDom`, `Screen` and `Published` |

**Zero searches and their controls** (`git grep -w -l T -- crates/css crates/layout crates/dom/elidex-dom-compat`): `ScrollState`, `BackgroundImages`, `CanvasDirty`, `IframeDisplayList`, `DocumentVisibility`, `caret`, `SystemTime` give 0; the controls `ComputedStyle` and `FormControlState` hit. `Instant` hits only the animation timeline. `InlineStyle` hits only the CSSOM serialiser and comments: the cascade reads the `style` attribute.

**Old layout output.** All raw reads of these components in `crates/layout` were traced (7 of `LayoutBox`, 3 `layout_box_mut`; the table and positioned code has no raw read of its own).

| Read | Written before it in the same pass? |
|---|---|
| atomic inline in the packer; first item for the baseline in flex and grid; `snapshot_box` of multicol; `reposition_atomic_box`; the page stamp | yes, the box is laid out just before |
| fragments; `ColumnFlowSlice`; `InColumn` | yes: cleared per pass; taken or removed by each inline layout; removed for the run and for the children of a broken box |
| `content_extent`, `shift_descendants_inner` (also moves `InlineClientRects`), `assign_inline_layout_boxes`, `find_tallest_monolithic` | **no**: P-box (a) to (d) |
| `InlineFlow`, in `shift_descendants_inner` and in paint | **no**: inline layout clears it, but flex and grid skip text. A block with text that becomes `display: flex` keeps the old flow, paint uses it, and a relative ancestor moves it in every pass: P-box (e) |
| `MulticolInfo`, in paint | **no**: it is never removed, so a box that is no multicol now still gets its column rules. Each pass gives the same result, so this is wrong today but is no gap of reuse: P-box (f) |

**Gaps found**

| | Input | How it can change with no render today being wrong | What closes it |
|---|---|---|---|
| G1 | a generated `::before` or `::after` node | It is a real child. `el.replaceChildren()` on an element with only generated children removes it. That is a `VerifiedPseudoEdit`: `authored` does not move and no box writer runs. Today the next frame generates it again. A layout read after the removal is already stale on main | `generated_revision` (NEW), advanced on `VerifiedPseudoEdit`. The pass advances it too, so `Published` stores the value at the end of `finish` |
| G2 | slot assignment while `projection_recovery_pending` | `set_manual_inputs` returns through `invalidate_world_projections`, which moves `descendants` only. Needs a tree whose links disagree; only a fixture makes one today | that function advances `authored` as well. A pass that makes generated nodes on such a tree then moves `authored` too and is never published |
| G3 | image pixels | the row is too wide, not too narrow: each canvas draw refuses the reuse, and the old pixels are kept alive | compare `(width, height)`. The display list reads the pixels itself. If the list is no longer always built, `#11-parent-display-list-holds-child-lists` must compare the pixels |
| G4 | a pass made by a layout read | not an input: the frame's duties are not done (§4.1) | `FrameDuties` (NEW) |

G1 rejected alternatives: ending the published phase on such an edit (the pass itself makes them), and a row over the markers (the pass makes new entities each time). The counter goes when generated nodes leave the tree (`#11-render-constructs-in-dom-tree`).

**What the search cannot see**: a component type that is inferred with no turbofish; a type parameter filled in another crate; a read behind a macro or a closure that the crate list does not name; a value inside a listed component that the projection leaves out and that layout starts to read later. The check of §6 is the guard for these.

## §4. What the skipped stretch does besides style and layout

| Duty | On a reused frame | Why that is right |
|---|---|---|
| `capture_before_change`, `take_before_change` | not run; a baseline captured by an earlier read stays | it equals the published styles, and the node set is the same. A later capture returns early; the next full frame consumes it |
| `sync_stylesheets` (keyframes) | not run | same sheets, same media. The frame's engine was synced by the frame pass (I2) |
| `detect_and_start_transitions` | not run | no computed value changed since the last frame, so nothing starts (CSS Transitions 1 §3) |
| its `reconcile_animation_targets` and `transition_generation` step | not run | no effect is active, so none can be cancelled. `RestartCssEffects` depends on which nodes are rendered, which is the same. The number only orders transitions |
| `sync_css_animations`, `apply_active_animations` | not run | `AnimStyle` is the same, and the first skips equal entries; no effect is active |
| `viewport_overflow` | keeps the value of the last frame pass | written only from a frame pass or the initial pass, and read by `content/scroll.rs` |
| layout, `ScreenViewport`, screen generation | unchanged | the boxes on the DOM are the published ones; the `innerText` cache keyed by the generation stays valid |
| generated nodes made again | they stay | their entities now live longer than a frame. No code may depend on a new entity per frame; H-rows of `render_constructs_effects` are run to confirm |
| bump of `inclusive_descendants_version` by those nodes | does not happen | `ContentState::re_render` sees no version change, so it does not clear the focusable list or rescan frames for nothing |

After the skip, as today: the display list (reads `ComputedStyle`, boxes, `InlineFlow`, `ImageData`, `FormControlState`, scroll and caret on the DOM), `update_viewport_scroll_dimensions` (reads `screen_content_extent`), `deliver_layout_observations`, and lazy frame loading. Before the test, as today: session flush and record delivery, `prune_unused_keyframes`, the focus fixup.

### §4.1 Are the frame's duties done?
A read (`ScreenRead::update_layout`) cascades with its own clone of the animation engine, keeps the baseline, and leaves transitions and `viewport_overflow` to the frame. Its pass is then published. Case: script sets `opacity` on an element with a transition, reads `getComputedStyle(el).width`, and the frame runs. All inputs match. If the frame reused that pass, the transition would never start.

Rule in `current(dom, needs)`: a frame needs `Done`, a read needs only `Open`. A pass whose duties are `Done` serves both; one with `Open` duties serves only a read. A frame and `run_initial_scripts` publish `Done`, a read publishes `Open`. The initial pass has done them: it sets `viewport_overflow`, drops the baseline, and `initialize_document_animations` does the rest. If that starts an animation, `eligible` refuses.

Rejected: running only the duties on top of a read-made pass. A started transition changes styles in the middle of the stretch, so it needs a second path through it. The cost of the rule is that a frame after a read-made pass runs in full, as today.

### §4.2 The frame after an animation ends
While an effect is active, `Inputs::read` gives nothing, so nothing is published. The frame that ends the last effect may still paint a sampled value. `Published` is absent, so the next frame runs in full and the cascade gives the base value. A layout read in between (for example in a `transitionend` listener) may publish a pass, but with its duties `Open`, so the frame still runs. Cells A1 and A2.

## §5. The new head comment of `screen.rs`
> One publication path for initial layout, frames and synchronous reads. Style and layout run again only when an input changed: a read or a frame can use a stable, completed pass. A frame needs a pass that a frame made, because only a frame starts transitions and animations.
>
> No later step repairs a missed input. A frame used to run always, and so it did repair one. Now a value that style or layout reads, and that neither advances a compared revision nor has a row in `Inputs`, stays wrong on the screen until something else changes. In tests, `check` runs the full pass on every reuse and compares.

The comment above `Inputs` keeps its rule and adds: "`RenderInputs` in `task_turn.rs` asks another question (is there anything new to paint?); a value belongs here only if style or layout reads it."

## §6. The comparison check
- **Switch.** `CHECK` (NEW) is a thread-local that is on by default under `cfg(test)`, so also on frame threads and content threads. A guard turns it off on its own thread only, so a cell that asserts a reuse renders on the test thread. The environment variable goes. Other crates and normal builds do not have the check.
- **On a reuse, frame.** Observe and build the display list from the published state. Run `style_and_layout`. Observe and build the list again. Compare. The `target` for the rendered text is the document element, or none if there is none.
- **On a reuse, read.** As today: observe, run the pass, observe. The `target` is that of the read.
- **What is compared.** `Observation`: styles, fragments, text, overflow, `ScreenContentExtent`, `ScreenViewport`. For a frame also `viewport_overflow`, the `Debug` text of the two display lists (`DisplayList` has no `PartialEq`), and that no effect and no animation event appeared. A re-run that publishes nothing is a difference too, not an `expect`.
- **Which nodes.** Nodes connected to the document (`is_connected`). A generated node is named by its parent and its sibling index. One that script has detached is not observed: it has no parent, nothing despawns it, and today's `observe` would panic on it.
- **It does not hide a fault.** `compare` (NEW) returns the first difference. The caller writes it with `std::io::Write` to `std::io::stderr()`, which the test harness does not capture, and aborts the process. A panic would be lost where a content thread is only joined. An abort fails one test only if each test has its own process, so the suite runs under nextest (§10).
- **It does not disturb a test.** The re-run keeps the `duties` mark, works on a private `transition_generation`, and does not add to `SCREEN_PASSES`. It moves the screen generation, and on a page with generated content also `inclusive_descendants_version` of the document. A frame does that on main; a read that is a hit does not. `render_changed` (`task_turn.rs`) compares that version, so a turn that only reads layout then renders once more than without the check. The versions are not put back: the slot projection stamps from them too. A test that counts renders or versions around a read on a page with generated content uses the guard; none was found today.
- **It sets the mutation dispatcher aside**: `take_mutation_dispatcher` before the re-run, `set_mutation_dispatcher` after it if there was one. So no mutation is counted and no Range moves. By reading, this is sound:
  - A frame has no dispatcher, because `unbind` clears it. A read in a bind has one. A pass clones nothing, so the assertion against a clone in this window cannot fire.
  - Of its seven consumers, five act on elements or attributes, or derive form labels and textarea defaults from authored text only. An equal re-run changes none of these inputs. The tree's own records (slots, child versions, lost focus) do not go through the dispatcher.
  - The other two hold positions: live ranges and node iterators. The re-run puts equal nodes back at equal indices, so an offset in an element stays right, as after a skipped pass.
  - **What goes stale**: a Range boundary, an iterator reference or a script variable that is a generated node itself. The re-run destroys that node; a skipped pass keeps it. No shell test holds one across two reads of one bind: the 7 lines with `createRange`, `setStart` or `createNodeIterator` under `crates/shell` name elements or authored text. So no test needs the check off for this. A new one that does uses the guard.
- **What it can still hide.** The re-run leaves fresh output behind, so a value that is not compared would be repaired by it. And it starts from the same old output, so it finds a read of that output only if the result changes from pass to pass. For both reasons every reuse cell of §9 also runs with the check off, and cells with old output are compared with a new page.
- **Cost.** A reused frame costs one full pass, which main pays now, plus two observations and one more list. Reads pay a pass they do not pay now. Acceptance: the shell suite takes at most 1.25 times main's time (same machine, 3 runs, median). If it is more, the number comes back to the driver before anything is narrowed.

## §7. `RenderInputs` and `Inputs`
They answer two questions in a row. `RenderInputs` (`task_turn.rs`) asks after a turn "is there anything new to paint?" and compares with the start of the turn. `Inputs` asks in the render "must style and layout run?" and compares with the last pass. Both look at `FormControlState`, but at different facts: value, checkedness and selection there, kind and intrinsic size here. Typing must be painted and needs no layout. So nothing is merged. The explanation stands once, above `Inputs`; `RenderInputs` gets one line that points to it.

## §8. Cost
Measured on main at the base (release, 5 runs, medians), before this plan and not by this PR: one page render after a frame load, on a page of 2,000 blocks, is about 230 ms: cascade 15, layout 143, display list 70, the rest 2. The comparison is under 0.05 ms. In 60 of 60 such renders the inputs matched, so main's own renders after a frame load are reusable. That page has almost no controls, images or links. No timing test for a page render exists on main in the shell. This PR adds `frame_render_timing` (NEW), ignored, in `content/frame_render_timing_tests.rs` (NEW). It runs in release with the check off and prints one row per case. For main's column the same file runs on main without its three new names (`CHECK`, `SCREEN_PASSES`, `FrameDuties`).

| Row | Page and act | Acceptance |
|---|---|---|
| R1 | 2,000 blocks; render with no change | style, animation and layout time 0 and `SCREEN_PASSES` +0; the total is at most main's display list time × 1.05 |
| R2 | R1's page with a child frame; one frame loads, the parent renders | the split before and after; 60 of 60 renders reuse |
| R3 | **many rows**: 1,000 text inputs, 100 selects with 50 options, 500 images, 1,000 anchors, 20 stylesheet links | the comparison alone is at most 1 % of that page's style and layout time |
| R4 | R3's page; the source of the last `<link>` changes with the same version, so every row is compared and the frame still runs | at most 1.05 × main |
| R5 | R1's page; one attribute changes; separately one paused animation | at most 1.05 × main, each |

R3 is where the cost can grow: `form_intrinsic_size` walks every option's text. If R3 fails, the fix is to keep the longest option length on the control, not to drop the row.

## §9. Tests
New files `screen/reuse_tests.rs` (NEW) and, for U4 and U5, `content/reuse_tests.rs` (NEW). Main runs every frame in full, so most cells are guards there; their proof is the mutant. Red on main is stated where it holds. **Before the edit of each cell one frame runs and the next would be reused** (`current` for a frame is true), except in F4, which is about that first frame.

**Two comparisons.**
- **Equal to a full pass** (the default). Keep the `Observation` and the display list text. Remove `Published`, run one frame with the check off, assert `SCREEN_PASSES` +1, and compare on the same page. Key: the entity; for a generated node its parent and sibling index. Left out: entities of generated nodes, generations, versions, detached nodes. It is the only one for states that exist only as component writes (C5, C6, the `kind` half of C7, C8 to C12).
- **Equal to a new page.** Build a page from the final state written as markup, with the same `Screen` values, and run one frame. Compare the display list text, `ScreenContentExtent`, and the boxes from `screen_geometry` of connected nodes. Key: the path of sibling indices from the document, with a step into a shadow root named as such. Left out: entities and component values that no box or list shows. Used where old output could survive a full pass: G1, S1 to S4, and one edit each of C1, C2 and C3. Not for pages with table wrappers: their tree depends on its history.

**Table 1: exactly one input changes, and the frame must run.** Each row asserts that `current` is false after the edit, `SCREEN_PASSES` +1, and equal to a full pass. C12 is the exception: `re_render` makes its own `Screen`, so no frame can run with the clone, and the cell asserts `current` only. Rows C5 to C11 also assert that `authored_revision` did not move, so that only the named row can refuse.

| | Edit | Mutant it kills |
|---|---|---|
| C1 to C3 | tree: insert, remove, move, attach a shadow root. Attributes: set, remove (class, `style`, `width` hint). Text: set, splice, also in `<style>` and in a shadow `<style>` | that writer does not advance the revision, one mutant for each of the three |
| C4 | `slot.assign()`; the same while a recovery is pending, on a page without generated content: host A gets a redirect to itself, one rejected `remove_child` sets the pending state (as in `slot_lifetime.rs` of `elidex-ecs`), one frame runs, then `slot.assign()` in the healthy host B. The cell asserts by `projection_recovery_sweeps_fixture` that the state is pending before the assignment | host version not advanced; for the second, G2's line removed (**red on main**, in `elidex-ecs`) |
| C5 | `ElementState` hover bit, rule with `:hover` | row `states` removed |
| C6 | `CustomElementState` becomes custom, rule with `:defined` | row `defined` removed |
| C7 | textarea `rows`; separately the control kind with an equal size | row `controls` removed; `kind` dropped |
| C8 | `IframeData` width | row `frames` removed |
| C9 | `ImageData` 1×1 → 2×1, then 1×1 → 1×2, then removed | row `images` removed; width or height dropped |
| C10 | `LinkStylesheet` source with the same version; separately the version with the same source | row `links` removed; one half dropped |
| C11 | `ScriptingDisabled` | its comparison removed |
| C12 | viewport, scale, colour scheme, engine mode, font database, registry; one row each, on a cloned `Screen` with only that field changed | the matching comparison dropped from `current`. A real resize also moves `media`, so only the clone can kill the viewport mutant; scale and colour scheme share the field `media` and one mutant |
| G1 | `replaceChildren()` on an element whose only child is `::before`; then a frame; separately then a layout read | the comparison of `generated` removed. The read cell asserts that the element has a marked child again. That is **red on main**: the read is a hit and the node stays missing |
| G1b | G1's page, two frames, no edit: the second is reused | `generated` read before the pass instead of after |
| G1c | G1's page with the check on: a full frame, a reused frame, a read hit | `observe` visits detached nodes (it panics) |
| P1 | a page with no generated content and an `@media print` rule that changes a visible value; `build_paged_pipeline` with a first page of no area; `current` for a frame is false, then a frame. The cell asserts that `authored_revision` and `generated_revision` did not move | `Published` not removed at the print entry |

**Old output.** Each cell makes its edit, runs one full frame and then one reused frame (`SCREEN_PASSES` +1, then +0), and is equal to a new page after each. It runs with the check off and once more with it on. These cells are red in code without P-text and P-box and green with them.

| | Page and edit | Without the PR named |
|---|---|---|
| S1 | `dir=auto` parent, child with a right-to-left `::before`; remove the class, separately add it | P-text: the direction is that of the old text |
| S2 | `i:nth-last-child(1 of :empty)`, the later `i` has a `::before`; both directions | P-text: the earlier `i` keeps or misses the match |
| S3 | parent with `position: relative; top: 10px`; its child, 5000px high, becomes `display: contents` | P-box: the extent keeps the old box and grows by 10px in each pass, so the check is red as well |
| S4 | the same parent; its child, a block with text, becomes `display: flex` | P-box: the text moves by 10px in each pass, so the check is red as well |

**Table 2: reuse.** Each asserts `SCREEN_PASSES` +0 and equal to a full pass, with the check off, and once more with it on.

| | Input | Expected | Mutant it kills |
|---|---|---|---|
| U1 | nothing changed | reused | `re_render` never reuses (**red on main**) |
| U2 | typing in an input; caret blink; scroll with a fixed and a sticky box | reused; the list shows the new text, caret and offset | the display list skipped as well |
| U3 | a canvas draws, same size | reused; new pixels in the list | pixels put back in the row (**red on main**) |
| U4 | a child frame repaints | the parent is reused and shows the child's new list | as U2, for the child's list |
| U5 | (in `content/reuse_tests.rs`, NEW, with `build_test_content_state`: `ContentState::re_render` is what delivers) a resize observer is added between two equal frames | reused; the observer fires once | observations delivered only on a full pass |

**Table 3: duties and animations.**

| | Input | Expected | Mutant it kills |
|---|---|---|---|
| F1 | set `opacity` with a transition, read `getComputedStyle(el).width`, frame | the transition runs from the old value | `current` ignores `duties` |
| F2 | set `animation-name` and the root's `overflow`, read, frame | the animation starts; `viewport_overflow` is the new one | as F1 |
| F3 | F1 with two reads, the second a hit | as F1 | a read hit marks the duties `Done` |
| F4 | first frame after load, no change | reused | the initial pass published as `Open` |
| F5 | read (captures the baseline), reused frame, set `opacity`, frame | the transition starts from the published value | reuse drops the snapshots and keeps the captured mark |
| A1 | a transition ends; next frame, no other change | the base value is painted, equal to a full pass | `eligible` without `has_active` |
| A2 | A1 with a `transitionend` listener that reads layout | as A1; the frame ran | `current` ignores `duties` |
| A3 | an effect that is delayed, paused, or filling | each frame runs | `has_active` replaced by `needs_frame_sample` or `has_running` |
| K1, K2 | `compare` on two observations that differ in one style, box, text, overflow, extent or viewport (K1); on two display lists that differ in one item (K2) | it returns a difference, for each | that part left out of `compare` |
| K3 | check on: frame pass, read hit | the duties are still `Done`; `SCREEN_PASSES` +0; a Range at offset 1 of an element with a `::before` has not moved | the re-run marks them `Open`, or counts itself, or keeps the dispatcher |
| K4 | K3, then a frame | reused; `SCREEN_PASSES` +0 | as K3, for the frame's re-run |

**Can the mutants be told apart?** Each row mutant of C5 to C11 is killed only by its own cell, because the revision is asserted equal. C12 is one cell per field of `Screen`, on a clone. "`current` ignores `duties`" fails F1, F2 and A2 and leaves F4 green; "initial pass as `Open`" fails only F4, because every other cell runs a frame first. "Read hit re-marks" fails only F3. "Drops the snapshots" fails only F5; dropping the mark as well changes nothing, because the next capture reads the same styles, so that is no mutant. In A3 the paused and the filling case kill both mutants; the delayed case is a guard. U2 and U4 share one mutant on purpose. The mutants run with the check off, or the abort comes before the cell's own assertion. Three are also run with the check on, to see the abort itself: C5, and the code without the correction of G1 and of G2. The last two show that the check finds the gaps of §3.2 by itself; the PR body says so.

**Existing tests that change**
- `published_screen_survives_reads_and_rebinding_but_not_geometry_writes` and `indexing_button_contents_preserves_the_screen_generation` (`screen/tests.rs`) compare generations and step aside for the environment variable. They count `SCREEN_PASSES` instead and lose the exception.
- Tests that count `RENDER_PASSES` do not change: it counts calls of `re_render`, and those are the same.
- The `render_constructs_effects` rows: no count is expected to change. The frame rows count through a dispatcher, and a frame has none, so they are zero on main too. The bound rows call the cascade and layout directly and never ask `current`. `ticks` prints the descendants version, which the re-run moves as main does. The first run of commit 3 confirms this.

## §10. Commits, file lengths, checks
0. Before this PR: P-text and P-box (§0), each a PR of its own.
1. `elidex-ecs`: `generated_revision`, and G2. With C4's second half and a unit test for the counter.
2. `screen`: `FrameDuties`, `generated`, the image row, the print entry with the `current` half of P1, `style_and_layout` moved out of `re_render`, the shared check with K1 to K3, the read halves of G1 and G1c, and the two tests that compare generations. Frames still always run. It may be written before the two PRs land, but it is judged green only on a base that has both: the check is on from here, and old output makes it red.
3. `re_render` asks `current`; the comments of §5 and §7; K4, the frame half of P1 and all other cells.
4. `frame_render_timing`, and the numbers of §8 in the PR body.

Lines at the base: `lib.rs` 910, `screen.rs` 271, `screen/tests.rs` 266, `pipeline.rs` 763, `task_turn.rs` 194, `crates/core/elidex-ecs/src/dom/mod.rs` 957, `crates/core/elidex-ecs/src/dom/slot/evidence.rs` 352. None is over 1000, and none may pass it: `dom/mod.rs` has room for 43 lines, and the counter needs about 10. No split comes first. `animation/frame_tests.rs` (1136) and `viewport_tests.rs` (1367) are not edited. `animation.rs` (681) changes one comment.

Checks: `cargo nextest run -p elidex-ecs -p elidex-shell --all-features` (the form of `mise run test`, one process per test; plain `cargo test` would lose the whole run at one abort); the shell suite timed against main (§6); each mutant of §9 run once at the final head; `mise run ci`.

**Known differences after this PR** (each is a full frame where less would do; none paints a wrong frame)
- The rows are world-wide, so a hover or an image on a detached node refuses the reuse. A hover bit refuses it even when no rule uses `:hover`: `#11-screen-inputs-rows-cover-whole-world`.
- A page whose table fixup makes or removes a wrapper, or moves an authored node, in every pass is never reused. One whose wrappers stay is reused.
- A page with `slotAssignment: 'manual'` is never reused if an assigned node, its parent or the host has a `::before` or `::after`: `can_preserve_pseudo_projection` refuses, so `authored` moves in each pass. `<details>` is not affected today, because `set_summary_slots` has no production caller.
- A paused or filled animation anywhere on the page keeps every frame full: `#11-animation-time-only-frame-gate`.
- The frame after a layout read that ran a pass is full (§4.1): `#11-frame-cannot-reuse-pass-of-layout-read`.
