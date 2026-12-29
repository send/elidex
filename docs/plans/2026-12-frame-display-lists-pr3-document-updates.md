# Each document decides about its own update (display list PR 3)

- **Umbrella**: `docs/plans/2026-12-frame-display-lists.md`, §6 and the row of PR 3 in §8. This file says how; the reasons are there. Where the two differ, §7 below says so and the PR changes the umbrella.
- **Tier (1)**: engine work.
- **Slot**: the PR 3 part of `#11-parent-display-list-holds-child-lists`. The slot stays open for PR 4 and PR 5.
- **Base**: written on the unload prompt (#1537), read again on main at `893971636`: the lists of §5 are the same. Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`.
- **On main already**: PR 0, PR 1, PR O (the threshold index and `isIntersecting` in the registration) and PR 2.

## §1. What changes

Today a turn in which only a frame changed renders the page as well, because a frame's update runs inside the page's. After PR 3:

1. each document has one question, `PipelineResult::needs_update` (NEW), and one flag, `update_due` (NEW);
2. `ContentState::update_documents` (NEW) is the only caller of `ContentState::re_render`: first the page, if it needs an update, then each frame of this thread that needs one, in tree order;
3. a frame's `ResizeObserver` and `IntersectionObserver` are delivered; a hidden document's are not;
4. a wheel scroll runs the part after the list, without an update of the page;
5. a reason that is left after a turn does not shorten the wait below the rest of the frame interval.

An `IntersectionObserver` with no root, in a frame, uses the frame's own viewport until PR 5 (`#11-frame-intersection-observer-implicit-root`, L3, 2027-02-28, registered with this landing).

## §2. Invariants

V1 to V7 and their pairs are in §2 of the umbrella. This PR is about V4 (order), V6 (whole update) and V7 (no lost reason). Three more facts hold in the code of this PR:

| | Fact | Where it is kept | Meets |
|---|---|---|---|
| P1 | An update clears its flag before it settles, and writes the version after its paint | `crate::settle_before_paint` clears `update_due` as its first statement; the two updates, `crate::re_render` and `ContentState::re_render`, write `listed_version` directly after their paint, where the page writes `last_render_dom_version` today | V7: a reason raised after the start of the settling stays; V6: the version is the one of the list |
| P2 | Script outside a turn leaves its reason in one of three ways: the caller ends with `page_changed`; it runs in `PipelineResult::with_baseline` (NEW), which compares; or, for input that was routed to a frame, the flag of the frame is raised | §5.1 to §5.3 name the way of each caller | V7: the form values and the focus have no version |
| P3 | The time of the last frame is written where it is today, and nowhere else | step 5 of `pump_turn_within`: once if `update_documents` updated something, once if a frame thread was admitted | the later clock of `docs/plans/2026-12-vm-animation-frame-callbacks.md` replaces both |

- **P1 and the style pass.** `paint` runs no script, but it changes the tree: the style pass takes `::before` and `::after` out and puts them in again, and `EcsDom::advance_descendants_version` moves the version of the ancestors for that edit too. So the version is read after the paint. A version from before it would make every document with generated content ask for an update for ever, and with a paused CSS animation it would also cascade again each time.
- **P1 and the unload prompt.** `ContentState::ask_user` calls `paint` without the settling. So it neither clears the flag nor writes the version, and it raises the flag in place of `render_owed`, which goes. A prompt inside an update (the rescan navigates a frame) comes after the settling, so its flag stays.
- **P1 and script before the settling** (`sync_dirty_canvases` ends in a checkpoint). What it changes is in the list of this update.
- **P1 and the focus fixup.** The fixup runs at the end of the settling. A `blur` listener can focus another control and disable it. The holder is then not focusable, the version already includes the change, and nothing asks again. So the settling ends with the question of step 17 once more: if the holder is still not a focusable area, it raises the flag, and the next update runs the fixup for it. The question is one function, `focus_needs_fixup` (NEW) in `crates/dom/elidex-dom-api/src/focus/update_steps.rs`, and `focus_fixup_steps` begins with it. A page that does this every time gets one update for each frame interval.
- **P2 and `TurnRender`.** `with_baseline` is `TurnRender::before_script`, the script, `needs_render`. No third comparison.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 2 | the page before its frames, frames in tree order | `update_documents` (NEW), `render_frames` (NEW) | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 3 | hidden | `deliver_layout_observations`, `needs_update` (NEW) | ✗ (a hidden document still builds its list) | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 4 | no visible effect | `needs_update` (NEW) | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 16, 19 | each document that is updated | `update_frame` (NEW), `after_list` (NEW) | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 17 | the holder is not focusable; it is not focusable again after the fixup | `focus_fixup_steps`, `settle_before_paint` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 22 | the picture shows the current state; the number of messages is ours | `send_picture` (unchanged) | ✓ | no |
| Intersection Observer §3.4.2 Pending initial IntersectionObserver targets | the whole section | a target without a first report asks for an update | `has_unreported_target` (NEW) | ✓ | yes |
| Resize Observer §3.4.5 Broadcast active resize observations | the last reported size is written | a registration without one asks for an update | `has_unreported_target` (NEW) | ✓ | yes |

**Breadth**: K=3 specs, M=8 rows. One PR.

### §3.1 User-input touch audit

No new input. A click or key in a frame, a wheel scroll and `observe()` reach the paths that they reach today; what changes is which document updates.

## §4. Mechanism

### §4.1 The question

```rust
// PipelineResult
listed_version: Option<u64>,   // None: no update has built a list
update_due: bool,

fn needs_update(&self) -> bool {
    self.update_due
        || self.listed_version != Some(root version)
        || self.runtime.has_pending_scroll()
        || self.has_dirty_canvas()
        || (self.is_visible() && has_unreported_target(&self.dom))
}
```

- `ContentState::last_render_dom_version`, `ContentState::render_owed` and `InProcessIframe::needs_render` go.
- `has_unreported_target` (NEW) is one function of `crates/api/elidex-api-observers/src/lib.rs`: some `ResizeObservedBy` has a registration without a last size, or some `IntersectionObservedBy` one without a previous value. It needs the DOM only, as `elidex_api_canvas::has_dirty_canvas` does, so no engine method is added. It needs no look at the registry: `observe` refuses an id that is not registered, and `unregister` removes the components before the id, so a component never names an observer that is gone.
- One delivery answers for every target, also for one without a box or outside the tree, so this reason ends with one update.
- The cost is one pass over the observed targets for each question. §8 measures it.

`render_changed` stays for its own callers (app mode, `finish_static_tasks`). U1 holds the two to one answer for the version, a scroll and a canvas.

### §4.2 The update

```rust
// ContentState, content/update.rs (NEW)
fn update_documents(&mut self) -> bool {
    let page = self.pipeline.needs_update();
    if page {
        self.re_render();
    } else if self.wheel_scrolled {
        self.after_list(false);
    }
    reconcile_focused_iframe(self);
    iframe::render_frames(self) | page
}

/// The page changed in a way that its version does not show.
fn page_changed(&mut self) {
    self.pipeline.update_due = true;
    self.update_documents();
}
```

- `update_documents` does not send. Its callers send afterwards, as today: a click sends after its navigations were drained.
- It writes no time. **The first statement of its body is where the frame clock of the animation frame plan (not on main yet) goes in**; nothing else has to move for it.
- **`#11-input-renders-once-per-message`** later changes "an input handler sets the flag and calls `update_documents`" to "only sets the flag". That is the body of `page_changed`, once.
- `re_render` keeps its order. It loses three things: the call of `re_render_all_iframes`; the second list at its end, because a change by the observers or by a `load` listener in the rescan is now a reason that stays; and both calls of `reconcile_focused_iframe`. The one call stands in `update_documents`, after what the page does and directly before the frames, so it sees what a script, the focus fixup and a layout observer moved. It also runs without an update of the page: a click in a frame can end with the page's focus where it was, because a `blur` listener of the page took it back. The page then has no reason to update, and the frame has to lose the focus that the click gave it.
- `after_list(tree_changed)` (NEW) is the tail of today's `re_render`: clear `wheel_scrolled`, deliver the page's layout observations, rescan if the tree changed, load near lazy frames. `re_render` passes whether `listed_version` is another one than before this update. After a wheel it is `false`: a page whose tree changed needs an update, which is the other branch.
- `render_frames` (NEW, `content/iframe/render.rs`): the current frames of this thread that need an update, in the order of `document_order_key`; `update_frame`; record `Shows`. It shares the selection and the order with `advance_document_animation_frames` through one helper with a filter. It returns whether one updated.
- `PipelineResult::update_frame` (NEW, `task_turn.rs`): `render_after_tasks`, then `deliver_layout_observations`. Frame threads call it in `render_and_send` in place of `render_after_tasks`. Whether the list is sent is asked after it (`ParentWaits`), so a held list does not hold back the update.
- `deliver_layout_observations` returns at once if the document is hidden or has no target. Otherwise it runs in `with_baseline`. A document without targets has no bracket and copies no form values; every bracket before it ended in its own checkpoint, so none is owed.

### §4.3 Step 5 of the turn

The order of the block stays: animation events, `run_turn`, `drain_frames`, window messages, `load` events, what is queued for others, `window.open`, focus, `run_frame_turns`, caret. Its answers go into flags, and its end is:

```rust
if state.update_documents() {
    *last_frame = now;
}
state.send_picture();
```

- `advance_document_animation_frames` raises the flag of each document that it advanced, the page's too, and returns nothing.
- `run_frame_turn` raises the flag of its document and returns nothing. A frame thread does not read the flag before PR 4.
- `navigated_iframe` of `route_window_opens` is not read here. The new document has never been listed, so it needs an update.
- `send_picture` moves out of the condition: a retired frame can leave a change without an update. It sends nothing if nothing is new.

### §4.4 The wait

`idle_wait_timeout` loses its zero for a frame that needs a render. In a visible tab, "the page or a current frame of this thread needs an update" stands beside `needs_animation_frame`: the wait ends at `last_frame + FRAME_INTERVAL`, at least 1 ms. In a hidden tab it does not shorten the wait, as for an animation frame.

This is about waking only. A turn that something else wakes earlier serves what is left too. A lower bound between updates is one rule for every reason, and the animation frame plan puts it at the head of `update_documents`; this PR adds no second one.

### §4.5 Visibility

`PipelineResult::set_visible` (NEW) sets the visibility and raises the flag when the document becomes visible. Its four callers are the four production writes after a document is built: two in the `VisibilityChanged` arm of `handle_message`, one in `iframe_thread_main`, one in `same_document_step`.

## §5. The lists the umbrella asks for

Taken on the base with `git grep -nP '\bre_render\s*\('`, `needs_render`, and `git grep -nP 'dispatch_event\(|dispatch_key_event\(|deliver_|fire_\w+\(|set_focus\(|blur_current\(|run_initial_scripts'`, without test files. Taken again on main before code.

### §5.1 Callers of `ContentState::re_render` (20, verified 2026-12-29 via the grep above)

| Where | Count | After PR 3 |
|---|---|---|
| `content/event_loop.rs`, step 5 | 1 | `update_documents` |
| `content/event_handlers.rs`: a click of the page, release, move, leave, Tab, key | 6 | `page_changed` |
| `content/event_handlers.rs`: a routed click, a routed key | 2 | `update_documents`. Of the page only the `set_focus` of a click runs script, in the page's `with_baseline`; a key runs none. The frame has its flag (§5.2) |
| `content/ime.rs` | 2 | `page_changed` |
| `content/message_dispatch.rs`: viewport, device facts, visibility | 3 | `page_changed` |
| `content/navigation.rs`: a restored scroll of a new page; `same_document_step` | 2 | `page_changed` |
| `content/mod.rs`: the two first renders | 2 | `update_documents`; no list yet is the reason |
| `content/link_nav.rs`, `content/drain_host.rs`: a frame was navigated | 2 | `update_documents`; the frame has its own reason |

`try_route_key_to_iframe` answers `Option<bool>` today, the bool being "the page has a frame to ship". It becomes "was it routed", a bool.

### §5.2 Writers of `needs_render` (8 in production)

| Where | After PR 3 |
|---|---|
| `make_in_process_entry`: `true` | goes; `listed_version` is `None` |
| `re_render_all_iframes`: `false` | the settling clears the flag |
| `run_frame_turns`, `advance_document_animation_frames` | the flag of the frame |
| `ask_frames_to_unload`: `true` for every frame asked | goes; `fire_beforeunload` runs in `with_baseline`, for the page, a frame here and a frame thread |
| `blur_iframe_focus` | the flag of the frame |
| `try_route_click_to_iframe` | the flag, only if something was hit |
| `try_route_key_to_iframe` | the flag, if the key was dispatched |

### §5.3 Script that runs outside a turn

| Script | What carries its changes |
|---|---|
| input of the page, IME, form controls, `resize`, media queries, `visibilitychange` | `page_changed` after it |
| a click or a key in a frame | in the page `with_baseline` around the `set_focus` of the click; in the frame its flag |
| `popstate` in `same_document_step` | `page_changed` after it |
| `hashchange` in `same_document_step` | `with_baseline`: it runs after the update |
| `StorageEvent`, `IdbVersionChange`, the four `Sw` arms of `handle_message` | `with_baseline` |
| `beforeunload` | `with_baseline` in `fire_beforeunload` |
| layout observers | `with_baseline` in `deliver_layout_observations` |
| `load` at an `<iframe>` whose first document is its last (`register_iframe_entry`, `FrameLoadEvent::Now`) | `with_baseline`: it runs in the rescan, after the settling |
| `load` at an `<iframe>` in step 5 | the baseline of the turn |
| `blur` and `change` in a frame that loses the focus | `blur_iframe_focus` raises the flag |
| animation events | `advance_animation_frame` answers yes if it dispatched one |
| the records, the custom element reactions and the fixup of the settling | the list of the same update |
| the initial scripts of a document | no list yet |
| `unload` | the document ends |
| app mode | not part of this (umbrella §6.2) |

### §5.4 Changes in the engine that no version shows

| Fact | Its reason |
|---|---|
| the caret | `update_caret_blink`: the flag |
| `:hover`, `:active`, an open select, composition text | `page_changed` of the handler |
| viewport, pixel ratio, colour scheme | `page_changed` |
| the wheel's scroll offset | the list is patched; `wheel_scrolled` |
| a scroll by script, a canvas | terms of the question |
| a restored scroll | `page_changed` |
| `:defined` of an element that was upgraded | not here: `#11-custom-element-defined-state-no-redraw`, a PR of its own before this one |

### §5.5 Writers of image pixels

`ImageData` is written at two places outside tests. `elidex_api_canvas::sync_dirty_canvases` is the canvas path, which `has_dirty_canvas` announces. `EcsDom::complete_image` is called by `load_images` only, and that runs in the loader before the document has a pipeline, so the first update follows. `set_image_fixture` is compiled for tests and with the `fixtures` feature, which only dev-dependencies turn on. No writer needs a new reason (verified 2026-12-29 via `git grep -nP 'complete_image|sync_dirty_canvases|load_images' -- crates`).

## §6. Tests

First, before any other code: T4 and T23 of the umbrella with the smallest change that makes them pass, because "the two engine calls work on a frame's pipeline" was read and never run. If they do not work there, this plan is wrong and stops.

Cells T1 to T24 and W1 to W3 of §9 of the umbrella, each with its mutant. T9's mutant stays ("the reconcile after the frames"). In addition:

| | Act | Expected | Mutant |
|---|---|---|---|
| U1 | one document; in turn a change of the tree, a scroll by script, a canvas draw; and none | `render_changed` against a baseline from just after an update, and `needs_update`, give the same answer | a term of `needs_update` goes |
| U2 | a page and a frame, each with `::before` content, a form, a drawn canvas, a reported target of each observer and a loaded image; once more with a paused CSS animation beside the `::before`; settle | page +0 and frame +0 for five turns; the wait is the poll interval | the version is written before the paint |
| U3 | a page with a `ResizeObserver` whose target changed; its `beforeunload` listener only calls `preventDefault`; the user answers "stay" | the next turn updates the page once, and the observer is called | `ask_user` does not raise the flag |
| U4 | a hidden tab whose page and frame need an update | the wait is not shortened | the term stands outside the visibility check |
| U5 | a key routed to a frame in another thread | page +0 | the routed key raises the page's flag |
| U6 | page and frame each have a resize observer, an intersection observer and a control that the fixup blurs; all change in one turn | the recorded order: the page's blur, resize, intersection, then the frame's. It is the measurement that `#11-cross-document-rendering-order` asks for | frames before the page |
| U7 | a `beforeunload` listener of the page sets the value of an `<input>`; no prompt, no new document | a later list has the value | no baseline in `fire_beforeunload` |
| U8 | an `<iframe>` without `src` is inserted; its `load` listener sets the value of an `<input>` of the page | a later list has the value | the `Now` event has no baseline |
| U9 | a wheel scroll and a change of the page in one turn, then a turn with nothing to do | `deliver_layout_observations` of the page ran once in the first turn and not in the second | `after_list` does not clear `wheel_scrolled` |

| U10 | the page's focused button takes the focus back in its `blur`; a click on an `<input>` of the frame | in the message of the click the frame is without focus and caret; page +0 | no reconcile without an update of the page |
| U11 | two buttons; A is disabled; its `blur` listener focuses B and disables B | B gets its `blur` in the next update, and then nothing asks | the settling does not ask step 17's question again |
| U12 | a page with background images; a resize observer makes no change and reads the layout | the list is built again in the same turn; page +0 in the next one | a read of the layout raises the flag |
| U13 | the same page; the observer makes an element outside the document and reads the layout | one more update, then none | `settle_backgrounds` does not raise the flag |
| U14 | a relative background URL; a `hashchange` listener calls `history.pushState` | page +1 in the next turn, with the images of the new base, then +0 | the comparison of a turn does not look at the base |
| U15 | a control in the frame has the focus; in one turn an observer of the page focuses a button there, and the frame has an update of its own | in the same turn the observer of the frame reads `<body>` as the active element, and the list of the frame is without the focus | the focus is compared before the observers of the page |
| U16 | a frame below a shadow root that is attached to its host but not among its children | the frame is updated; then +0, and the wait is the poll interval | the wait counts a frame that the updates leave out |
| U17 | script of a settled frame scrolls its window | frame +1 with the new offset in its list, then +0 | `update_frame` does not take the scroll |

**Tests that change**
- `in_process_iframe_late_needs_render_skips_idle_wait` states the zero wait. It becomes `a_frame_that_needs_an_update_waits_for_the_next_frame`: above zero, at most the frame interval; after one turn the frame needs nothing.
- T6 of the umbrella: with no other reason to wake, the next update of the frame comes after the interval. The cell passes the time in and counts the frame's updates.
- Two cells of `content/picture_tests.rs` expect a late change in the message of the turn: `what_a_load_listener_changes_is_in_the_message_of_the_turn` and `the_end_of_a_frame_comes_with_what_an_observer_changed`. Now the list of the turn has no glyphs and the next one has four (umbrella T19). The end of the frame stays in the message of the turn. Both get a name that says so.
- `take_sends` counts calls, also those that send nothing, and step 5 now calls in every turn. It is split: `take_sends` counts messages, `take_send_calls` (NEW) counts calls. R8 and the cells outside a turn that look for a second call read the calls; the cells that expect 0 in an idle turn read the messages; a cell that asks whether the page was updated reads the counter of updates.
- Readers of `last_render_dom_version` and `render_owed` (`event_loop.rs`, `event_loop/tests/typed.rs`, `event_loop/tests/child_positions.rs`, `render_constructs_effects/content.rs`, the two files of unload prompt tests) read `listed_version` and `update_due`.
- `RENDER_PASSES` becomes a counter in `PipelineResult`, compiled for tests. Its three readers count for each document. In `visibility_tests.rs` the turn of a frame's timer or message expects frame 1 and page 0, where it expected 2 in all.
- Tests that call `state.re_render()` call `page_changed()`. `re_render` is private to `content/update.rs`, so a missed one does not compile.

## §7. Changes to the umbrella, in this PR

- §6.2 "The wait", last sentence. New: "A reason that is left (`needs_update`) is also one of the conditions for taking the next frame." And one sentence more: a reason that is left does not wake the loop earlier, but a turn that something else wakes serves it.
- §9, T6: the expected column says "with no other reason to wake, the next update comes after the interval".
- §6.2 "The version": written in both updates after the paint, `crate::re_render` and `ContentState::re_render`, because the unload prompt split settling and painting. A paint alone is no update and writes nothing.
- §6.1 "Focus": one pass of `reconcile_focused_iframe`, not two, after the layout observers of the page and directly before the frames, also when the page does not update.
- §6.2: the focus fixup asks again after it ran (`focus_needs_fixup`).
- §6.3: `has_unreported_target` reads the DOM only.

## §8. Speed

Base: main after #1510 (`18574113b` or later). Release, one run at a time; time ≤ 1.05, or instructions ≤ 1.02 where the scatter is larger than the distance to the line.

| Row | Expected |
|---|---|
| a timer changes a frame; page of 2,000 blocks | less: no page render |
| a timer changes the page; the frame is idle | equal |
| a turn with nothing to do, 0 and 1,000 observed targets | one pass over the targets more, twice in a turn |
| a turn with nothing to do, 100 idle frames | two questions for each frame |
| a click in the page; a click in a frame | equal; less |
| the rows of `content/frame_render_timing_tests.rs` | equal |

The row of 100 idle frames is judged by its absolute time, not by the ratio: a turn asks each frame twice whether it needs an update, about 0.2 µs each time. The answer is not taken once and handed to the wait: script that runs after the updates makes it old, and the next update would then wait for up to 100 ms.

## §9. Size and order

- `content/mod.rs` has 962 lines and `content/event_handlers.rs` 977. Commit 1 moves `re_render` and `paint` to `content/update.rs` (NEW) and changes nothing else. `event_handlers.rs` must not grow; its share is replacements.
- `fire_beforeunload` returns first for a destroyed document; the baseline goes around the dispatch and `flush_with_ce_reactions`, both.
- `needs_update`, `with_baseline`, `set_visible` and `update_frame` go into `task_turn.rs` (244 lines). `lib.rs` (914) gets two fields, the statement in the settling and the one after the paint.
- Commit 2: T4 and T23. Then the question and its writers, `update_documents`, the wheel, the wait.
- With the background images of #1567, an update ends with their selection (`settle_backgrounds`). If script changed an input, the flag is raised. If it only read the layout, the list is built again without an update. A turn in which only pixels arrived builds the page's list and moves no clock.
- Expected: about 370 lines of code changed, 750 of tests, without the move and the renames in tests. An estimate.

**Read again on main before code**: the three lists of §5; whether another change of `lib.rs` and `crates/core/elidex-render/src/builder/` landed in between; §1.3 and §5 of the animation frame plan.

## §10. Not here

| | Receiver |
|---|---|
| a frame thread updates only when it needs to, and its picture reaches the tab | PR 4, `#11-oop-iframe-parent-rerender-on-child-frame` |
| the root of an observer in a frame | PR 5, `#11-frame-intersection-observer-implicit-root` |
| one time for an update, and the lower bound between updates | `docs/plans/2026-12-vm-animation-frame-callbacks.md`; `#11-input-renders-once-per-message` |
| resize observations loop back before the paint (HTML §8.1.7.3 "update the rendering" step 16.2). Until then a change by a `ResizeObserver` waits for the next update, which is a defect against that step | `#11-resize-observer-no-loop-back` |
| each step over all documents | `#11-cross-document-rendering-order` |
