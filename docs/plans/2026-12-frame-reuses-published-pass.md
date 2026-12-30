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

**Two PRs landed first**, P-text as #1326 and P-box as #1349. I1 (§2) says that a pass reads no output of an earlier pass. That was not true at the base of this plan. It is true with both PRs, and this PR starts from a main that has them.
- **P-text**: `dir=auto` and `:empty` do not read the text of `::before` and `::after`, and `:link` reads the `href` attribute instead of a bit that the cascade left (#1326).
- **P-box**: a pass leaves only what it made, and layout reads no output of an earlier pass (#1349, `docs/plans/2026-12-screen-layout-publication.md`). Six defects were read, none was run. (a) `content_extent` counts the old box of an element that has become `display: contents`. (b) `shift_descendants_inner` moves old boxes again in every pass, so equal inputs give unequal results. (c) `assign_inline_layout_boxes` takes any `LayoutBox` for that of an earlier fragment; that a page can reach this is not confirmed. (d) `find_tallest_monolithic` reads the old height of an inline child that has no box now. (e) an old `InlineFlow` is painted, and moved in every pass (§3.2). (f) an old `MulticolInfo` is painted (§3.2); that result does not change from pass to pass. How they are closed is that plan's subject.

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
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 16.2.1 | styles are recalculated, no input of layout changed: layout is kept (§11) | `finish` of `Pass` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | 16.2.5, 16.2.6, 17, 22 | resize observations; focus fixup; update the user interface | none; all still run on a reused frame, the fixup before the test | ✓ | yes |
| WHATWG HTML §4.12.4 The slot element | `assign()` step 5 | assign slottables for a tree: the links agree; they do not (G2) | `invalidate_world_projections` | ✓ | yes |
| WHATWG DOM §4.2.3 Mutation algorithms | replace all 5 | the removed child is a generated node | `EcsDom::generated_revision` (NEW) | ✓ | yes |
| CSS Transitions 1 §3 Starting of transitions | style change event | before-change style is that of the previous event; no change | `style_and_layout` (NEW), `FrameDuties` (NEW) | ✓ | yes |
| CSS Animations 1 §2 CSS Animations Model | an animation starts, or its name is removed | after a layout read; no change | `FrameDuties` (NEW) | ✓ | yes |

HTML does not say how step 16.2.1 is done. It asks for the result of recalculation, and a result whose inputs have not changed is the same result. CSS Transitions 1 §3 leaves open when a style change event occurs. This engine makes one per frame. A read is not one: it keeps the baseline (`layout_reads_leave_transition_start_and_baseline_to_the_frame`).

**Breadth**: K=4 specs, M=7 rows (one of them for §11). **Split decision**: K=4 suggests a split; this stays one PR. The rows are few, and the corrections of §3.2 are the entry condition of the skip.

### §3.1 User-input touch audit

| Input | Path | Effect on the test |
|---|---|---|
| pointer moves, press, focus | `ElementState` bits | the `states` row; style runs in full, and layout too unless §12 keeps it |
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
| `FormControlState` | replaced size; which children get boxes (`is_drop_down_select`) | row `controls`: kind and intrinsic size, the only facts read |
| `IframeData` | replaced size | row `frames` |
| `ImageData` (decoded image, drawn canvas) | replaced size, column fill | row `images`; **gap G3** |
| `LinkStylesheet` | sheet collection | row `links`: version and source |
| `ScriptingDisabled` | UA sheet choice | `scripting_disabled` |
| viewport, media, engine mode, fonts, property registry | cascade, layout | fields of `Screen` |
| `ActiveAnimations` | `apply_samples` | `eligible`: `next_pass_can_differ` refuses |
| generated `::before`, `::after`, markers, and their text | layout; on main also `dir=auto` and `:empty`, before the pass has made them again (P-text) | made by the pass itself, and `resolve_tree` writes the text with no revision; script can remove a node: **gap G1** |
| anonymous table boxes | table fixup; matching sees them as elements (`#11-render-constructs-in-dom-tree`) | made by the pass. Making a wrapper or moving an authored node advances the revision, so that pass is not published. Moving a generated node into a wrapper that exists is a `VerifiedPseudoEdit` and moves only `generated`, which `finish` stores last |
| `ComputedStyle`, `AnimStyle`, `LayoutBox`, `ScreenViewport`, `ScreenContentExtent` (read by `content/scroll.rs` and by the display list), `InlineFlow`, `InlineText`, `InlineClientRects`, `ColumnFlowSlice`, `InColumn`, `MulticolInfo`, `ListItemMarker`, fragments | later steps of the same pass, but see "old layout output" | outputs. Box writers end the published phase. `ComputedStyle` is also written by `apply_samples` (in the pass) and by `prepare_print_style`: print can leave the phase published if its first page has no area, so `build_paged_pipeline` removes `Published` first |
| `CollectedStylesheet`, prepared slot projection and routes; UA sheets, system font list | collection, flat tree, cascade, shaping | caches of rows above; fixed for the process, inner locks only memoise |
| `Unloading`, `Destroyed` (markers on the Document that a later PR adds) | neither style nor layout | no row is needed |

**Inputs that change without a write:**

| Source | Finding |
|---|---|
| time | `needs_frame_sample` (`crates/css/elidex-css-anim/src/engine.rs`) is "an effect runs or waits for its start, has no sample yet, or had its timing edited". A paused effect and a finished one with fill `forwards` or `both` are not in it once they are sampled: their sample is in the published styles, and time does not change it. The pass that starts, resumes or edits an effect sets it before it ends, so that pass is not published for reuse. The effects of a new document start after its first pass, which is published without them: a sampling that takes an effect out of `needs_frame_sample` retracts the published pass (`sample_targets`). So time can change no value while the test holds. `next_pass_can_differ` (same file), the one question that `eligible` asks, is this or an overlap: the element has an animation that stands still and a transition whose duration and delay add up to more than zero. *Starting of transitions* compares the published style, which holds the sample, with the cascaded one, which does not, so one more pass can start a transition; the frame then runs. `#11-animation-sampled-value-dependency-reads` gives both sides the sample and takes this branch away. No clock is read elsewhere in style or layout |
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
| `detect_and_start_transitions` | not run | no computed value changed since the last frame, and no element has both a sample in its published style and a transition (row "time"), so nothing starts (CSS Transitions 1 §3) |
| its `reconcile_animation_targets` and `transition_generation` step | not run | nothing of an effect changed, so none can be cancelled. `RestartCssEffects` depends on which nodes are rendered, which is the same. The number only orders transitions |
| `sync_css_animations`, `apply_active_animations` | not run | `AnimStyle` is the same, and the first skips equal entries; the sample of each effect is constant and is in the published styles |
| `viewport_overflow` | keeps the value of the last frame pass | written only from a frame pass or the initial pass, and read by `content/scroll.rs` |
| layout, `ScreenViewport`, screen generation | unchanged | the boxes on the DOM are the published ones; the `innerText` cache keyed by the generation stays valid |
| generated nodes made again | they stay | their entities now live longer than a frame. No code may depend on a new entity per frame; H-rows of `render_constructs_effects` are run to confirm |
| bump of `inclusive_descendants_version` by those nodes | does not happen | `ContentState::re_render` sees no version change, so it does not clear the focusable list or rescan frames for nothing |

After the skip, as today: the display list (reads `ComputedStyle`, boxes, `InlineFlow`, `ImageData`, `FormControlState`, scroll and caret on the DOM), `update_viewport_scroll_dimensions` (reads `screen_content_extent`), `deliver_layout_observations`, and lazy frame loading. Before the test, as today: session flush and record delivery, `prune_unused_keyframes`, the focus fixup.

### §4.1 Are the frame's duties done?
A read (`ScreenRead::update_layout`) cascades with its own clone of the animation engine, keeps the baseline, and leaves transitions and `viewport_overflow` to the frame. Its pass is then published. Case: script sets `opacity` on an element with a transition, reads `getComputedStyle(el).width`, and the frame runs. All inputs match. If the frame reused that pass, the transition would never start.

Rule in `current(dom, needs)`: a frame needs `Done`, a read needs only `Open`. A pass whose duties are `Done` serves both; one with `Open` duties serves only a read. A frame and `run_initial_scripts` publish `Done`, a read publishes `Open`. The initial pass has done them: it sets `viewport_overflow`, drops the baseline, and `initialize_document_animations` does the rest. If that starts an animation, `eligible` refuses until it stands still, and the sampling at which it stops retracts the pass.

Rejected: running only the duties on top of a read-made pass. A started transition changes styles in the middle of the stretch, so it needs a second path through it. The cost of the rule is that a frame after a read-made pass runs style in full, as today, and layout unless §12 keeps it.

### §4.2 The frame after an animation ends
While an effect is in `needs_frame_sample`, `Inputs::read` gives nothing, so nothing is published. The frame that ends the last effect may still paint a sampled value. `Published` is absent, so the next frame runs in full and the cascade gives the base value. A layout read in between (for example in a `transitionend` listener) may publish a pass, but with its duties `Open`, so the frame still runs. Cells A1 and A2.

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
| A1 | a transition ends; next frame, no other change | the base value is painted, equal to a full pass | `eligible` without the row of time |
| A2 | A1 with a `transitionend` listener that reads layout | as A1; the frame ran | `current` ignores `duties` |
| A3 | an effect that is paused or filling; one that runs or is delayed; each edit of a held one; one that holds its value at the first frame; a held one beside a transition | reused; each frame runs; the frame runs and shows the sample of its time; the first frame runs and shows the sample; the values and events of full passes | `needs_frame_sample` replaced by `has_active` or by false; no retraction at the sampling; no branch for the overlap |
| K1, K2 | `compare` on two observations that differ in one style, box, text, overflow, extent or viewport (K1); on two display lists that differ in one item (K2) | it returns a difference, for each | that part left out of `compare` |
| K3 | check on: frame pass, read hit | the duties are still `Done`; `SCREEN_PASSES` +0; a Range at offset 1 of an element with a `::before` has not moved | the re-run marks them `Open`, or counts itself, or keeps the dispatcher |
| K4 | K3, then a frame | reused; `SCREEN_PASSES` +0 | as K3, for the frame's re-run |

**Can the mutants be told apart?** Each row mutant of C5 to C11 is killed only by its own cell, because the revision is asserted equal. C12 is one cell per field of `Screen`, on a clone. "`current` ignores `duties`" fails F1, F2 and A2 and leaves F4 green; "initial pass as `Open`" fails only F4, because every other cell runs a frame first. "Read hit re-marks" fails only F3. "Drops the snapshots" fails only F5; dropping the mark as well changes nothing, because the next capture reads the same styles, so that is no mutant. In A3 (`screen/held_effect_tests.rs`) a held effect kills `has_active`, and one that runs or is delayed kills false. U2 and U4 share one mutant on purpose. The mutants run with the check off, or the abort comes before the cell's own assertion. Three are also run with the check on, to see the abort itself: C5, and the code without the correction of G1 and of G2. The last two show that the check finds the gaps of §3.2 by itself; the PR body says so.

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

**Known differences after this PR** (each runs more than it must; none paints a wrong frame)
- The rows are world-wide, so a hover or an image on a detached node refuses the reuse. A hover bit refuses it even when no rule uses `:hover`: `#11-screen-inputs-rows-cover-whole-world`.
- A page whose table fixup makes or removes a wrapper, or moves an authored node, in every pass is never reused. One whose wrappers stay is reused.
- A page with `slotAssignment: 'manual'` is never reused if an assigned node, its parent or the host has a `::before` or `::after`: `can_preserve_pseudo_projection` refuses, so `authored` moves in each pass. `<details>` is not affected today, because `set_summary_slots` has no production caller.
- An effect that runs or is delayed anywhere on the page keeps every frame full: `#11-animation-time-only-frame-gate`.
- The frame after a layout read that ran a pass runs style in full (§4.1), and layout unless §12 keeps it: `#11-frame-cannot-reuse-pass-of-layout-read`.

## §11. Second PR: style ran, layout is kept
**What**: when the style pass has run and nothing that layout reads differs from the last publication, `finish` of `Pass` does not call `layout_tree`. The boxes of the last pass stay.
**Slot**: `#11-state-change-redoes-whole-layout`. This is its first PR. The slot stays open for a change of colour alone.
**Base for the cites of §11 to §20**: `aa9f4e6a1` (`origin/main`). Cites are file and symbol. Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Everything was read, not run. New symbols are marked (NEW).

**Why.** One hover changes one row of `Inputs`, `states`. `current` refuses, and `finish` lays out the whole page. On a page of 1,119 elements this was measured once, on an earlier main, in release: one hover took about 1,209 ms, about 1,006 ms of it in layout, and no computed style had changed. A click does it twice, for the press and for the release.

### §11.1 What this PR decides

| | Question | Decision | Decided by |
|---|---|---|---|
| D1 | where the published `ComputedStyle` is held | the published value is the one on the node when the pass begins. The writer that first replaces it with another value moves it into a component beside it, `SinceLayout<T>` (NEW), until layout has run or is kept. No full copy | ECS: per-entity state is a component; then cost (§13) |
| D2 | how the old `Published` reaches the decision | `begin` moves it into the pass (the field `last`, NEW) instead of dropping it | design: one test, one owner |
| D3 | which inputs may differ | the row `states` only | search of layout's reads (§14) |
| D4 | generated nodes, marker text, generated text | nodes by `generated_revision`, which `Published` already holds; texts by the same `SinceLayout<T>` | design: one mechanism for all that the style pass writes |
| D5 | what the new `Published` is made of | the publication code of `finish`, unchanged and not branched: the generation on the DOM, which is the old one, and the new inputs | design: one publication path |
| D6 | how the check sees it | the check of §6 also runs after a kept layout, at all three callers, and its re-run always lays out | design: one check |

The specification leaves this open: HTML asks for up-to-date style and layout and does not say how (§3). So no row was decided by a spec.

**One test.** `Screen` stays the only owner of the question. Its answer gets two stages. `Published::layout_inputs_hold` (NEW) compares everything but `states` and the duties. `current` is that, plus `states`, plus the duties. The decision in `finish` is that, plus "no style output changed". So a row of `Inputs` is compared in one place and cannot be in one stage and be forgotten in the other.

## §12. The decision, and where things live

`finish` of `Pass`, in order:
1. `held` is true if all of these hold. The cheap ones come first.
   - there is a `last`, and `last.layout_inputs_hold(dom, &screen)`: `published_screen_generation` is `last.generation`; `generated_revision` is `last.generated`; viewport, media, mode, fonts and registry are those of `last.screen`; `eligible` holds; `revision`, `scripting_disabled`, and the rows `defined`, `controls`, `frames`, `images`, `links` match;
   - `style_outputs_changed` (NEW) is false;
   - `before` is there and still matches. This is the proof of today that nothing moved during the pass. It does not replace the comparison with `last`.
2. If `held` is false, run `layout_tree`.
3. `settle_style_outputs` (NEW).
4. Publish, with the code of today.
5. Return `LayoutRun::Kept` or `LayoutRun::Ran` (NEW, `#[must_use]`).

Step 1 is asked in `finish` and not in `begin`, because only there have all writers of the pass run: the cascade, the generated content, the overflow propagation and the samples.

**The comment at the decision** (the coarse key and its receiver): "The key is all of `ComputedStyle`, so a change of colour lays out too; the split of the style components in `#11-layout-reads-components-per-entity` narrows it to what layout reads."

| File | Symbol | Change |
|---|---|---|
| `crates/core/elidex-ecs/src/dom/style_output.rs` (NEW) | `StyleOutput` (NEW), `SinceLayout<T>` (NEW), and on `EcsDom`: `put_style_output`, `edit_style_output`, `take_style_output`, `style_outputs_changed`, `settle_style_outputs` (all NEW), and for tests `changed_style_outputs` (NEW), the list of the nodes | §13. It stands beside `layout_output.rs`, which does the same for what layout writes |
| `crates/core/elidex-ecs/src/dom/tree_clone.rs` | the table of the clone policy | `SinceLayout` is not copied |
| `crates/css/elidex-style/src/walk.rs` | `resolve_and_attach_style`, `propagate_root_overflow` | write `ComputedStyle` through the new functions |
| `crates/css/elidex-style/src/pseudo.rs` | `generate_pseudo_entity` | the same |
| `crates/css/elidex-style/src/generated_content.rs` | `resolve_tree` | writes and removes `ListItemMarker`, and writes the generated `TextContent`, through them |
| `animation.rs` | `apply_samples` | edits `ComputedStyle` through them |
| `screen.rs` | `last` (NEW) of `Pass`, `Published::layout_inputs_hold` (NEW), `LayoutRun` (NEW); `begin`, `current`, `finish`; head comment | the decision |
| `lib.rs` | `style_and_layout`, `re_render`, `run_pass` and `update_layout` of `ScreenRead` | hand `LayoutRun` on to the check |
| `pipeline.rs` | `run_initial_scripts` | the same |
| `screen/check.rs` | `ObservedNode`, `Rerun::start`, `LAYOUT_RUNS` (NEW), `rerun_initial` (NEW) | §16 |
| `crates/layout/elidex-layout/src/layout/mod.rs` | comment of `layout_tree` | it says that a screen render always runs `layout_tree` first; that is no longer so |

**The head comment of `screen.rs`** (§5) gets this paragraph: "A pass runs style and then asks again, for layout alone: if every other input is that of the last publication and no value that the style pass wrote differs from the one published, the boxes of that publication stay, and it is published again with the new inputs."

## §13. D1: where the published values are

**The published value needs no copy.** While a `Published` is usable, the values on the DOM are the published ones (I4). A pass that publishes ends with them there. After it, only four things write `ComputedStyle` in production code, and each is covered:

| Writer | How it is covered |
|---|---|
| the style pass: `resolve_and_attach_style`, `generate_pseudo_entity`, `propagate_root_overflow` | through `put_style_output` and `edit_style_output` |
| samples: `apply_samples` | through `edit_style_output` |
| layout: `fixup` and `create_wrapper` (`crates/layout/elidex-layout-table/src/fixup.rs`) | they run only inside a layout, so before the publication. What they write is part of the published value |
| print: `prepare_print_style`, through the same walk | `unpublish` runs first, so there is no `last` |

How the list was made: `insert_one`, `insert` and `spawn` with a style in the argument, over several lines, and `get::<&mut ComputedStyle>`, in every file that names `ComputedStyle`, tests left out. A writer that the search missed would leave no trace in `SinceLayout`. The check (§16) is the guard for that.

**The component.** `SinceLayout<T>` has three values:
- `Same`: `T` is as layout last saw it, or was written with an equal value.
- `Added`: there was no `T`.
- `Was(Box<T>)`: the value that layout last saw. The first write of a value that is not known to be equal puts it there (`is_known_equal`). Later writes leave it.

`T` is a `StyleOutput`: `ComputedStyle`, `ListItemMarker`, `TextContent` of a generated node. No component counts as `Same`.

**"Changed" is computed at the end, not at the write.** `style_outputs_changed` asks each type of `StyleOutput` in turn and stops at the first entity with `Added` and a `T` there now, or with `Was(old)` where `T` is missing or differs from `old`. Its list for tests, `changed_style_outputs`, yields all of them. A→B→A is therefore no change. This happens on real pages: with `html { overflow: hidden }` the cascade writes `hidden`, and `propagate_root_overflow` resets it to `visible` (CSS Overflow 3 §3.1.4), in every pass. The components name the entities, so a later partial layout can ask the same question for each.

**After layout ran or was kept**, `settle_style_outputs` sets every component to `Same` and drops the boxes. It must also run after a layout that is not published: otherwise `Was` would keep the value of an older layout, and a later change back to it would look like no change.

**Lifetime.**
- An entity that is despawned takes the component with it. There is no table to clean.
- A new entity, or one that gets its first style, is `Added`. The first style and the component go in with one insert, so the entity moves between archetypes once.
- An entity that left the tree: `authored_revision` moved, so `layout_inputs_hold` has refused already.
- A detached entity: the walk does not write on it, so it stays `Same`. Every connected entity that the pass writes is compared. One that it does not write has its old value.

**The ratchet of the render phase's tree writes** (`.claude/tools/render_constructs_ratchet.py`) counts the three functions when they name `TextContent`, because a generated text is tree data. Its row E5 is the same write as before under the new name. Style outputs of other types are not tree data and are not counted, as before.

**Equality** is `PartialEq` of the type. A NaN is unequal to itself, so layout runs. `0.0` and `-0.0` are equal; `crates/layout` never asks for the sign of a zero (`is_sign`, `signum`, `copysign`, `atan2` give 0; the control `to_bits` hits). The value is always written, also when it is equal, so readers see what they see today.

**Cost for a page of about 1,100 elements.** S is the size of `ComputedStyle`: by adding up its fields about 1 KB, not measured; the timing test prints it.

| | Time per pass | Memory that stays | Memory during a pass |
|---|---|---|---|
| chosen | one comparison per element. It ends at the first field that differs. One allocation and one move of S for each changed element | 16 bytes per element, about 18 KB | S for each changed element |
| a full copy as a second component | one comparison and one clone per element, with its heap parts (`font_family`, tracks, counters) | S per element, about 1.1 MB, and the heap parts | the same |

**Rejected**
- A full copy at each publication: the row above, and two places that hold one value.
- `BeforeChange` (`animation.rs`), which already clones the styles before a frame. It holds the last frame, not the last publication: a read keeps it and publishes a newer pass. It also leaves out the nodes that `eligible_for_effects` refuses, and `take_before_change` takes it away before the cascade.
- A comparison at the write alone, or a counter of writes: A→B→A counts as a change.
- A list in the pass or in `Screen`: per-entity state outside the entity, and each writer in three crates would need a way to it.
- `Was(T)` without the box: an archetype column of S for every element, also when nothing changed.

## §14. D2 to D4: the inputs of layout

**D2.** `begin` removes `Published`, as today, so no reader can take it during the pass. It now puts it into the field `last` of the pass. `finish` compares `last` with the DOM as it is then. The generation is compared there too: if any box writer ran since the publication, or during the pass, `published_screen_generation` is `None` or another number. The duties of `last` are not asked. A frame after a pass that a layout read made may keep the boxes, because its own duties run in this pass.

**D3.** Only `states` may differ. Layout does not read it: `git grep -wl ElementState -- crates/layout` gives one file, `layout/tests/table_fixup.rs`. The control, `git grep -wl ComputedStyle -- crates/layout`, hits production files. The functions of `elidex-form` that layout calls (`form_intrinsic_size`, `is_drop_down_select`) do not take it either; the row `controls` holds what they read. In `crates/core/elidex-ecs` the tree code reads it only to clear lost focus.

`defined`, `links` and `scripting_disabled` are not read by name in `crates/layout` either. They stay on the side that must be equal: no measured case needs them, and one that is added needs its own search in its PR.

**Fonts.** The row compares which database it is, not what its files hold. The database keeps the bytes of a file once a face of it is selected. It also keeps that a file could not be read, of a candidate too, so a file that comes back does not change what a text measures (cell E6). A candidate that was read and not selected is read again at each probe. So a font file that is rewritten while the program runs can change a layout with an equal row. A whole reuse has the same gap today. It is closed in the database, whose reads stay fixed for its lifetime (`#11-font-file-opened-for-each-shaping`). No row is added here.

**D4.**

| What | Compared by | Why it is enough |
|---|---|---|
| a `::before` or `::after` made or removed | `generated_revision`, equal to `last.generated` | every link and unlink of such a node is a `VerifiedPseudoEdit` and moves it, or is not verified and moves `authored_revision` (`publish_link_version`, `advance_descendants_version`). The walk removes and makes these nodes in every pass, so a page that has one always lays out |
| the style of a generated node | `SinceLayout<ComputedStyle>` | a new node is `Added` |
| generated text | `SinceLayout<TextContent>` | today the node is always new. When generated nodes outlive a pass (`#11-render-constructs-in-dom-tree`), this comparison is what sees that `attr()` gives another text with an equal `content` |
| marker text | `SinceLayout<ListItemMarker>`, also for a removal | layout does not read the marker today (`git grep -wl ListItemMarker -- crates/layout` is empty, same control) and the display list is always built. The comparison costs one string per list item, and is there before markers become boxes |
| authored text | `authored_revision` | the writers in `crates/core/elidex-ecs/src/dom/text_data.rs` |

**Anonymous table boxes.** Matching sees a wrapper as an element with the tag `table`, `tr` or `td`, so the cascade gives it the values of the UA sheet for that tag (`border-spacing: 2px`, `padding: 1px`, …). Layout then writes the inherited style. The published value is that of layout. The cascade's value differs from it, so such a page lays out in every pass. If the two are equal, keeping is right. No rule of its own is needed.

**What does not keep layout after this PR**, on purpose: a page with a generated `::before` or `::after`; a page with an anonymous table box; a page with an effect in `needs_frame_sample`; any changed value of `ComputedStyle`, colour among them.

## §15. D5, and what a kept layout does not skip

**The new `Published`.** Step 4 reads the generation and the generated revision from the DOM. Both are those of `last`. It takes the new inputs from `before` and the duties of this pass. It does not know whether layout ran. So the next frame compares with the new `states` and reuses the pass whole. `held` includes that `before` matches, so a kept layout is always published.

**The work of a frame.** `capture_before_change`, `take_before_change`, the cascade, `viewport_overflow`, `detect_and_start_transitions`, `sync_css_animations` and `apply_active_animations` run in every pass, as today, in `style_and_layout`. Only the call of `layout_tree` is inside the test. If the pass starts an effect, `eligible` refuses in `finish`: layout runs, and nothing is published, as today. This also holds when the sample equals the published value, which it does in the first frame of a transition.

**Values that depend on the generation.** The text cache of `rendered_text.rs` in `crates/layout/elidex-layout/src` is keyed by it. It reads styles, text and boxes, and all are equal. `ScreenViewport` and `ScreenContentExtent` stay those of the last layout, for an equal viewport and equal boxes. The display list and the layout observations are made in every frame.

**A frame after a layout read** (§4.1) gains from this: with equal inputs it still runs style, for its duties, but keeps the layout of the read.

## §16. D6: the check
- **When.** After a pass that returned `Kept`, as after a whole reuse: in `re_render` (`rerun_frame`), in `update_layout` (`Rerun`), and in `run_initial_scripts` (`rerun_initial`, NEW: `start` of `Rerun`, a pass, `finish` of `Rerun`, before the display list is built). `#[must_use]` makes a new caller of `finish` meet the question. Normal builds drop the value.
- **What.** From the state that the pass left, style and layout run again in full, and `compare` sees the same parts as in §6. A difference ends the process. `ObservedNode` gets one more part, the rectangles of `InlineClientRects`, which is what `getClientRects()` reads for an inline box of several lines. The check does not compare them today: the outer box and the text can be right when one of them is missing.
- **The re-run must lay out.** Without a change it would find equal inputs and keep the layout itself, and compare nothing. That is true for whole reuses as well. So `Rerun::start` calls `unpublish` after it has read the duties and the observation. Then there is no `last`, and `finish` lays out. There is no switch for it.
- **Counting.** `LAYOUT_RUNS` counts the calls of `layout_tree` in `finish`. `Rerun` puts it back, like `SCREEN_PASSES`.
- **Limit.** The re-run starts after the pass, so it has the old layout output before it. For this reason every cell that keeps layout also runs with the check off and is compared with a full pass, and L1, L12 and L13 with a new page (§9).

## §17. Invariants and where they meet
- **J1 Inputs**: layout is kept only if each input of layout but the style outputs equals that of the last publication.
- **J2 Style outputs**: `SinceLayout` holds the value of the last layout for each value that differs from it, whoever wrote it.
- **J3 Boxes**: the layout output on the DOM is that of `last.generation`.
- **J4 Duties**: a kept layout skips no work of a frame.
- **J5 Publication**: a kept layout is published, with the old generation and the new inputs.
- **J6 Check**: each kept layout is compared with a pass that lays out.

| Pair | Where they meet | What holds | Cell |
|---|---|---|---|
| J1 × J2 | a hover and a new image size in one turn: all styles are equal | the row `images` refuses | L8 |
| J1 × J3 | the row matches, a box was written in between | the generation refuses | L9 |
| J1 × J4 | the pass starts an effect | `eligible` is asked in `finish`, after the duties | L10 |
| J1 × J5 | the next frame | it compares with the new `states`, not with the old | L1 |
| J1 × J6 | a row is moved to the side that may differ | the check sees other boxes | L8 without the row, check on |
| J2 × J3 | A → B with layout → A | `settle_style_outputs` ran after B, so A is a change | L2 |
| J2 × J4 | the cascade writes B, the sample writes A back | equal at the end; the active effect refuses | L10, E3 |
| J2 × J5 | a kept layout, then a real change | the values on the DOM are still the published ones | L2 |
| J2 × J6 | a writer that does not use the new functions | the check sees another box | E3; the check in every shell test |
| J3 × J4 | the pass changes the viewport's overflow only | the boxes stay, `viewport_overflow` is new | L4 |
| J3 × J5 | read hit after a kept frame | the generation still fits | L1 |
| J3 × J6 | the check makes a new generation | cells count runs, not generations | K5 |
| J4 × J5 | a frame after a read | the pass is published with its own duties, `Done` | L11 |
| J4 × J6 | the re-run of a frame runs the duties again | it finds an equal baseline and starts nothing; events are compared (§6) | L10b, K5 |
| J5 × J6 | the check removes `Published` | the re-run publishes again with the same duties | K5 |

**Spec.** One branch is added to the table of §3: style is recalculated and layout is kept. The other steps of that table are not touched. The overflow propagation, the counters and the generated text keep their steps; only the function that stores the result changes.

## §18. Cost and measurement
New rows in `frame_render_timing`, release, check off. The page is `STYLE` with 1,100 blocks, except where the row says otherwise.

| Row | Page and act | Acceptance |
|---|---|---|
| T1 | hover on and off, no rule for it | `LAYOUT_RUNS` +0 in 60 of 60 renders; the time falls by at least 0.95 × the time of `layout_tree` alone on main, which is a row of its own (T1b) |
| T1b | `layout_tree` alone, on T1's page | printed |
| T2 | hover that changes one colour: everything is compared, layout runs | ≤ 1.05 × main |
| T3 | a class on `body` that changes the inherited colour of every element | ≤ 1.05 × main. The most boxes of `Was` |
| T4 | one attribute changes, no style changes | ≤ 1.05 × main |
| T5 | T2 with 500 custom properties on the root | ≤ 1.05 × main |
| T6 | the page of R3, with T2's act | ≤ 1.05 × main |
| T7 | the first load, up to the first frame | ≤ 1.05 × main |
| T9 | a timer replaces the text of one node before every frame: the revision moves each time, so the frame pays for the comparison and for settling, and lays out | ≤ 1.05 × main |
| T10 | hover on a parent that changes the colour 10,000 children inherit; 12 renders in place of 60. Every child gets a box of `Was` and layout runs, so this page only pays | ≤ 1.05 × main |
| T11 | one of the 500 custom properties on the root changes: no element shares its map with the last layout, so every comparison looks into the maps | ≤ 1.05 × main |
| T8 | the size of `ComputedStyle` and of `SinceLayout<ComputedStyle>` | printed; the second is at most 16 bytes |

**The statistic.** Build main and the branch once each, with the same timing file (without the names that main does not have). One round is one start of one binary and gives, for each row, the median of its 60 renders. That is one sample. Run 15 rounds of each binary, in turn: main, branch, main, branch. The result is the ratio of the two medians of 15. Beside it, each round of the branch is divided by the round of main before it, and the 4th and the 12th of the 15 sorted ratios are given (an interval that holds the median with a probability of 96%). **If that interval contains the limit**, 15 more rounds of each are run, once, and the ratio of the medians of all 30 decides; the interval is then the 10th and the 21st. First do the same with main against main (A/A). If a ratio of the A/A run is outside 0.98 to 1.02, the machine is not quiet enough, and the run does not count. The PR body gives both tables, and says which pages gain nothing: those with a generated `::before` or `::after`, and those with an anonymous table box.

**Custom properties.** `custom_properties` is an `Arc` of a map. When the value type of the map was only `PartialEq`, `==` compared the maps for every element, although the elements share one, and T5 was 1.28 × main. So `ComputedCustom` and its parts are `Eq`, which lets equal pointers end the comparison, and the walk keeps the old `Arc` of an element that declares custom properties when the new map equals it, so its descendants inherit the same pointer (E7). T11 was then 1.08 × main: where the map has changed, every write compared the old and the new one. So a write does not look into two maps: another pointer counts as "perhaps changed" and moves the old style into `Was`. The comparison at the end stays exact, and the first difference ends it (E8). If another row fails, the number goes back to the plan; the comparison is not narrowed by hand.

**The shell suite** takes at most 1.25 × the time of main, as in §6: each kept layout costs one more pass there.

## §19. Tests
New file `screen/layout_keep_tests.rs` (NEW). A helper `keeps` (NEW) and a helper `lays_out` (NEW) make one frame after `ready` and an edit. Both assert `SCREEN_PASSES` +1. `keeps` asserts `LAYOUT_RUNS` +0, `lays_out` +1. They compare nothing, because `assert_full_pass` removes `Published` and publishes a pass of its own: called between two acts it would repair what the next act is to find. So **a cell of several acts runs once for each prefix of its acts, each time on a new page, and `assert_full_pass` comes only after the last act of the run**. Where nothing is published (L10, and the second half of L10b) it cannot be used; those cells look at the effect and at the next frame. **Every cell runs with the check off and once more with it on** (`check_off_and_on`). "Red" means red on main, once the counter is there. "Guard" means green on main; its mutant is the proof.

**Kept**

| | Input | Expected | Red / guard; mutant it kills |
|---|---|---|---|
| L1 | the hover bit on an element, and `b:hover { color: red }` that does not match it; then a frame; then a read | kept; the frame after it reuses the whole pass (`SCREEN_PASSES` +0), and so does the read; equal to a new page. The same with `ACTIVE`, and with `FOCUS` on an input (the focus fixup would clear it elsewhere) | **red**; `states` compared for layout; `last` dropped in `begin`; publication with the old inputs; publication left out after a kept layout |
| L4 | (a) `html { overflow: hidden }` and L1's act; (b) `html:hover { overflow: hidden }` and the hover bit on `html` | kept, both; in (b) `viewport_overflow` is the new one | **red**; "changed" decided at the write; `viewport_overflow` taken only from a pass that laid out |
| L10b | `#x:hover { transition: opacity 1s }`, hover, frame; then `opacity` by script, frame | the first frame is kept, and `transition_generation` moves by 1 in it; the transition starts in the second | **red** for the first half; a kept pass skips the duties. The start in the second frame alone would not show it: the next detection finds the old and the new value all the same |
| L11 | set `width`, read layout, frame; then a frame | the read lays out, the first frame keeps, the second reuses the whole pass | **red**; the duties of `last` asked for layout |
| L11b | the hover bit, then a read, with no matching rule; then a frame | the read keeps and publishes `Open`; the frame keeps | **red**; `last` used only by frames |
| L13 | a `span` over three lines in a narrow block, L1's act | kept; its rectangles are three, and are those of a new page | **red**; the rectangles of a kept layout lost or cut (a value that is wrong in both passes on one page is seen only against a new page) |
| L12 | a script reads layout during the load | the pass of `run_initial_scripts` keeps the layout of the read; the first frame reuses it; equal to a new page | **red**; as L11 |

**Laid out**

| | Input | Red / guard; mutant it kills |
|---|---|---|
| L2 | `#x:hover { padding-left: 9px }`: hover on, off, on, with a frame each; between two of them a kept frame (L1's act) | guard; the style outputs not asked; `settle_style_outputs` left out, or run only when layout is kept |
| L3 | `#x:hover { color: red }` | guard. It states the coarse key. The PR that narrows the key turns it into a kept cell |
| L5 | `#x:hover::before { content: 'a' }`: hover on, then off | guard; `generated` not compared. When the hover ends the node is removed, no style differs, and only the counter sees it |
| L5b | a page with a constant `::before` elsewhere, L1's act | guard for today's limit; the receiver in §20 turns it |
| L6 | generated text changes: `#x:hover { counter-reset: c 5 }` with `content: counter(c)` in a `::before` inside `#x`; separately `content: attr(data-x)` and the attribute set in the same turn as L1's act | guard, no mutant of its own: the generated nodes are new, so L5b's comparison refuses first. E4 has the mutant. The new text is shown |
| L7 | `<div style="display: table-cell">` in a plain block, L1's act | guard; the published value taken before layout wrote the wrapper's style |
| L8 | L1's act and, **in the same turn**, the size of an image without a width in CSS; separately the kind or size of a control; separately the width and the height of a frame element | guard; the row not compared for layout; `last` replaced by `before`, which already has the new size |
| L8b | each of `defined`, `links` (source, version), `scripting_disabled`, `revision`, and each value of `Screen` on a clone (C12), without a style change: `layout_inputs_hold` is false | guard; that comparison dropped |
| L9 | one `put_output` of an equal box between the publication and L1's act | guard; the generation not compared |
| L10 | `#x { opacity: 0; transition: opacity 1s } #x:hover { opacity: 1 }`, hover | guard; the decision taken in `begin`, or before the duties. The first sample is 0, the published value, so only the new effect refuses. `eligible` is part of both comparisons in `finish`, so dropping it from one alone is no mutant. The cascade already writes 1 here, so a decision in `begin` would refuse too; the second page starts an animation, whose cascade gives the published style, and only that one kills the decision in `begin`. After the frame: the element has the active effect, there is no `Published`, and the next frame makes a pass and lays out (`SCREEN_PASSES` +1, `LAYOUT_RUNS` +1) |

**In the crates below**

| | Cell | Mutant it kills |
|---|---|---|
| E6 | (`font_data/tests.rs`) a candidate whose file is away while a text is shaped; the file comes back; the same text: the same face as before. A new database reads the file | the failed read is not kept |
| E7 | (`elidex-style`) `body` declares a custom property and a child inherits it. Resolved again with the same sheet: each has the same `Arc` as before. With another value: both have the new one | the walk does not keep the old map; it keeps the old map also when the new one differs |
| E8 | (`style_output.rs`) a style is written with another `Arc` of custom properties: the old one is in `Was`. The node is yielded when the maps differ, and not when they are equal | the write looks into the maps; the end compares pointers |
| E1 | (`style_output.rs`) every sequence of up to three of put A, put B, take, on a node with A and on one with nothing: `changed_style_outputs` yields the node exactly when the end differs from the start. After `settle_style_outputs` it yields nothing | a second write replaces `Was`; a removal not seen; `Added` and then removed counts as a change |
| E2 | (`style_output.rs`) two nodes, one changed: it yields that one. A despawned node is not yielded. The boxes are gone after settling | the answer is one flag for the document |
| E3 | (`animation.rs`) an active effect that samples another value: `apply_samples` leaves the target, and no other node, in `changed_style_outputs`. A sample equal to the value of the last layout, after a cascade with another one: no node. After `settle_style_outputs`, with no cascade before it, a sample leaves the target | the sample is written past `edit_style_output` |
| E4 | (`elidex-style`) a generated node that stays, `content: attr(data-x)`, the attribute changes, `resolve_generated_content` runs: the node is yielded | the text written with `insert_one` |
| E5 | (`elidex-style`) a fixture whose styles are put on by hand, as in the tests of `generated_content.rs`: the cascade would bake the reset of the `ol` into its style, and a later `start` would change nothing. `start` of the `ol` changes, `resolve_generated_content` runs: the items are yielded for `ListItemMarker`. An item becomes `display: none`: it is yielded for `ListItemMarker`, asked for that type alone, because its style differs as well | the marker written or removed past the functions |

E4 and E5 are not frame cells. In a frame each of these cases also moves `authored_revision`, a style or `generated`, so a frame could not show which comparison refused.

**The check**

| | Cell | Mutant it kills |
|---|---|---|
| K5 | check on; a kept frame, a kept read, a kept initial pass: the generation has moved, so the re-run laid out; `SCREEN_PASSES` and `LAYOUT_RUNS` are as without the check; the duties are as before; the next frame reuses the pass | a caller does not ask the check; `unpublish` left out of `Rerun::start` (K3 of §9 dies too); the counter not put back |
| K6 | the code without the row `images` for layout, L8 with the check on: the process ends. Run once by hand, like the three mutants of §9 | the check cannot see a kept layout |

**Can the mutants be told apart?** Without `states` in the allowed side only the kept cells fail. In L8 the styles, the counters and the generation are equal, so only the row can refuse. In L9 all rows are equal. In L10 the styles are equal at the end, and `generated` and the revision have not moved. L5's second half has no changed style. `last` replaced by `before` fails L8 and leaves L1 green. The mutants run with the check off, as in §9.

**Existing cells.** C5 stays: its rule changes `width`, so layout runs. No cell of §9 counts layouts. `assert_full_pass` still makes a full pass, because it removes `Published`. F1 to F3 stay: an effect starts, or a style changes.

**Condition by condition**

| Requirement | Section | Cells |
|---|---|---|
| 1. one test, in stages | §11.1, §12 | L1, L8b |
| 2. compared with the old `Published`, not with `before` | §14 D2 | L8, L11 |
| 3. all inputs but `states` equal | §14 D3 | L8, L8b |
| 4. all styles equal after the last writer; what layout wrote counts as published | §13 | L2, L3, L4, L7, E1, E3 |
| 5. the same generated nodes and equal texts | §14 D4 | L5, L5b, L6, E4, E5 |
| 6. the old layout output is valid | §12, §14 D2 | L9 |
| 7. the duties run | §15 | L4b, L10, L10b |
| 8. the new `Published` is whole | §15 | L1, L11, L12 |
| 9. the check | §16 | K5, K6, L13; every cell twice |
| 10. the coarse key and its receiver; "changed" per entity | §12, §13 | L3, E2 |

## §20. Commits, file lengths, scope
1. `elidex-ecs`: `style_output.rs`, the row of the clone table; E1, E2.
2. The writers in `elidex-style` and `animation.rs` use it; `finish` settles after `layout_tree`. E3, E4, E5. No behaviour changes.
3. `screen.rs`, the callers, the check, the comments; the cells L and K.
4. The rows of §18, and the numbers in the PR body.

Lines at the base: `screen.rs` 257, `screen/check.rs` 262, `lib.rs` 880, `pipeline.rs` 826, `animation.rs` 681, `crates/css/elidex-style/src/walk.rs` 579, `pseudo.rs` 89, `generated_content.rs` 452, `content/frame_render_timing_tests.rs` 202, `crates/core/elidex-ecs/src/dom/mod.rs` 969 (it gets the line of the new module only), `layout_output.rs` 587. None is over 1,000 and none passes it, so no split comes first. `screen/frame_reuse_tests.rs` has 877; the new cells go into the new file.

Checks: `cargo nextest run -p elidex-ecs -p elidex-style -p elidex-shell --all-features`; each mutant of §19 once at the final head; the table of §18.

**Out of scope, and who takes it**

| | Taken by |
|---|---|
| a change of colour alone keeps layout | the split of the style components in `#11-layout-reads-components-per-entity`; then the rest of `#11-state-change-redoes-whole-layout` |
| a page with generated content keeps layout; a page with an anonymous table box does | `#11-render-constructs-in-dom-tree` |
| a hover that no selector reads runs no style | `#11-screen-inputs-rows-cover-whole-world` |
| a frame where only time moved | `#11-animation-time-only-frame-gate` |
| a frame after a layout read skips style too | `#11-frame-cannot-reuse-pass-of-layout-read` |
| layout of a part of the page | no slot here; `SinceLayout` on the nodes names the entities |
