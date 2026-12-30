# Animation frame callbacks: `requestAnimationFrame` and `cancelAnimationFrame`

Slot `M4-13:#raf-tick`, Owner VM P4. **Status: revised a second time, after the review of `79ccdbaf1` (13 findings) and the rulings PM 4265 and PM 4266. The PM reads the diff; there is no further review round.** Two PRs under this one memo: **A**, the clock and the opportunity, then **B**, the operations.

**Base: main `c3f383a4e`.** Every **[read]** was read there. Main has moved since (to `0f41869df`), in no file that this memo cites (`git diff --stat c3f383a4e origin/main`). Two pieces of work land before PR A and are not on main:

- unload 3b (PR #1537, branch `unload-prompt-3b`, read at `a895907458d4`);
- display list PR 3 (`docs/plans/2026-12-frame-display-lists.md` §6), which has no code yet.

**The premise of this plan is main after both have landed** (order: unload 3b, display list PR 3, A, B; ruling PM 4239, basis: PR 3 makes `ContentState::update_documents` the one entry of an update and the one caller of `ContentState::re_render`, so the opportunity is added once, at its head). Every statement about their code carries **[planned]**, and "Read again at the start" in §5 checks each one. Positions are given by function and phase, never by line.

Marks: **[read]** the code was read; **[grep]** a search decided it; **[webref]** the specification text was read with `.claude/tools/webref`; **[planned]** code of the two PRs above; **[predicted]** nothing was built or run. No cargo command was run for this plan.

## §0. Scope

**In**: both operations on `Window`, for every document that has a rendering: the tab's document, a frame on the content thread, a frame on its own thread. With them, the one clock of rendering opportunities: when an update is an opportunity, and that animation events, callbacks, style and paint of one opportunity share one time.

**The two PRs** (ruling PM 4265, PM 4266; basis: finding 13 of the review, and One issue, one way: B adds to what A built and rewrites none of it):

| PR | Holds | Alone it is |
|---|---|---|
| **A** | the clock; `take_frame_opportunity`; animation events at the opportunity; the early opportunity for a changed size; the rule for a frame's request; `FrameThread::turn`; the mailbox term of the wait; the collection of what the update's script asks of others, with the focus field; the answer of `advance_animation_frame`; the result of the selection, for two passes | complete, and not worse than main at any point (§1.3 "What this closes" holds without callbacks) |
| **B** | the two operations; the map; the run; the callback pass; the term in `needs_animation_frame`; the rule for tasks that wait (§1.6), with the removal of the drain after the canvas sync | the operations, on the clock of A |

What B adds to each function of A is in §1.12.

A frame on its own thread is not painted into the tab until display list PR 4 (`#11-oop-iframe-parent-rerender-on-child-frame`): the parent drops its lists **[read]** `IframeRegistry::drain_frames`. Its events and callbacks run and its lists are built. So for such a frame both PRs are shown by tests, not by pixels.

**Out**, each with a receiver:

| Left out | Why | Receiver |
|---|---|---|
| Dedicated workers | A worker here has no rendering update and is never told about visibility or frames **[read]** `vm/worker_thread.rs`. See §1.9 | `#11-worker-animation-frame-callbacks`, registered at B's landing |
| `requestIdleCallback` | its own algorithm and task source; §1.10 | stays in `M4-13:#raf-tick`, which B therefore does not close |
| Paint between opportunities, after input or a timer; and what a paint directly before a navigation does once paints have a lower bound | settled (PM 4238, PM 4265, PM 4266): this plan owns the clock, the events and the callbacks; the paint comes under the bound later | `#11-input-renders-once-per-message` (CI/tools) |
| One order of steps over all documents of a tab | events and callbacks are ordered over the documents of one thread; style, observers and paint still run document by document, and a frame on its own thread is outside the list | `#11-cross-document-rendering-order` (Layout, 2027-01-15) |
| A wake of the parent's loop by a frame's thread | a request, a wish or a window message from another thread waits for the parent's next turn, up to the poll interval of 100 ms, as its pictures do today | PR-5 of `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md` (`#11-webcrypto-ops-not-in-parallel`), the one wake of the loop |
| The operations as own properties of the window, and their receiver check | every operation of `Window` is on `Window.prototype` here and checks no receiver (§1.11) | `#11-webidl-global-interface-members-own` (L3, 2027-03-31); `#11-vm-host-receiver-brand-check-unification` |
| The full steps of *report an exception* | shared by all callbacks | `#11-html-report-an-exception` (open, VM P4) |
| Tasks of IndexedDB, caches, files and selection wait for the next turn | the end of a bracket clears the state that they deliver to (§1.6) | `#11-vm-task-turn-remaining-sources` (open, DOM), which itself waits for PR-0b and C4 |
| Tasks run inside the focus fixup of a render, and the fixup's place before style | exist today for every script | `#11-fixup-author-js-render-phase` (open); O1 on `#11-focusable-area-being-rendered` |
| What a frame's document asks of others (`window.open`, a focus request, storage and service worker messages) | never collected today: every collector reads the tab's document only **[grep]** `take_queued_for_others`, `take_pending_window_opens`, `take_pending_focus`. Recorded as (T3) in `docs/plans/2026-07-s5-4-sandbox-enforcement.md` | `#11-browsing-context-model-window-open-postmessage`; §8 O7 |

A service worker never has these operations: the mixin is included by `Window` and `DedicatedWorkerGlobalScope` only **[webref]**.

### Lens

| Principle | Which way it decides |
|---|---|
| Specification first | The rendering update is one task with one time: events (step 11), callbacks (step 14), style (step 16), paint (step 22). Decides the order (§1.1), the one time (§1.3) and the run (§1.6). It asks for no callback in a document that is being replaced, which decides §1.4 |
| ECS-native first | "Is a frame wanted", "did the viewport change since the last opportunity" are questions asked of the present state, not subscriptions. Against a list of documents that registered for frames, and against a flag that each message arm would have to set |
| Side-store → component | The map's key is a registration number, not an entity, so the rule does not apply to it; its lifetime is class 2 of the taxonomy (§1.7). The frame time stays in the `DocumentTimeline` component |
| Concurrency by phases | One owner, one window in the turn. Against a second timer or thread that calls back, and against a frame's thread that samples without its parent's admission |
| One issue, one way | One clock, one function that takes an opportunity, one predicate for "a frame is wanted", one rule that answers a frame's request, one entry into a task turn, one place where waiting tasks are taken in. Against a map entry in the timer heap (§1.8) and against a second place for the two operations (§1.11) |
| Layering mandate | The VM holds and calls the callbacks; the shell decides when; the trait between them names no engine |
| Ideal over pragmatic | Against callbacks at the rate of input or of a busy loop, and against a clock for callbacks only |

The rows agree. What they leave to weigh is in §8.

## §1. Mechanism

### 1.1 The turn

Today step 5 of `pump_turn_within` (`crates/shell/elidex-shell/src/content/event_loop.rs`) starts with `iframe::advance_document_animation_frames`, then runs tasks and timers, and renders at the end **[read]**. After display list PR 3 the turns of the page and of its frames come first and `ContentState::update_documents` follows **[planned]**. PR A puts the opportunity at the head of that function.

| # | Phase of step 5 | Function that owns it | PR | Specification |
|---|---|---|---|---|
| 1 | Tasks, due timers, arrivals of the tab's document | `PipelineResult::run_turn` | — | event loop, task steps |
| 2 | Messages of frames on other threads: pictures, wishes, frame requests (answered by the rule of §1.5) | `IframeRegistry::drain_frames` | A | — |
| 3 | Window messages, `load` of finished frames | `WindowInbox::deliver`, `iframe::fire_finished_frame_loads` | — | tasks |
| 4 | What the tab's document queued for others up to here: storage changes, IndexedDB and service worker messages, the focus request, `window.open` | `ContentState::collect_for_others` (NEW): today's block at today's place, as one function | A | — |
| 5 | Tasks of the frames on this thread | `iframe::run_frame_turns` | — | tasks |
| 6 | **Is this update an opportunity?** If so the time is taken and the clock moves | `ContentState::take_frame_opportunity` (NEW), the first statement of `update_documents` **[planned]** | A | the steps in parallel; update the rendering, steps 1 to 5 |
| 7 | Animation events of every selected document, parent first, each with its microtask checkpoints | `run_document_frames` (NEW, `content/iframe/render.rs`; `advance_document_animation_frames` grown and renamed) → `PipelineResult::advance_animation_frame` | A | step 11 |
| 8 | **Callbacks of every selected document that took the sample, parent first** | the second pass of the same function → `PipelineResult::run_animation_frame_callbacks` (NEW) → `HostDriver::run_animation_frame_callbacks` (NEW) | B | step 14 |
| 9 | The update of the page, then of each frame here; send | the rest of `update_documents` **[planned]** | — | steps 16 to 22 |
| 10 | What the script of phases 7 to 9 queued for others | `collect_for_others` again | A | — |
| 11 | Navigations that the turn's scripts asked for | `drain_synchronous_phase` (step 6 of the turn) | — | later tasks |

Phases 7 and 8 run only if phase 6 took an opportunity. Phase 9 runs whenever a document needs an update **[planned]**.

- 7 is finished for **all** documents before 8 starts for the first. The specification has two loops, not one. A builds the selection once, runs pass 1 over it and keeps for each document whether its timeline took the sample; B adds pass 2 over that result.
- The selection is taken once (step 2 fixes the list). It holds the frames by reference while the parent runs **[read]**, so a listener or callback of the parent that removes a frame's element does not end the frame's document in the middle; the rescan after the list does. The frame's listeners and callbacks run once more in this opportunity, exactly once, as the fixed list says.
- A document whose timeline takes no sample is left out of 7 and 8 and keeps its callbacks: a document before its first render, which has no timeline yet, and an instant that is not later than the last sample **[read]** `DocumentTimeline::sample_frame`. Today `advance_animation_frame` answers one `bool`, "render needed", which is false both for "no sample" and for "sampled, nothing to paint" **[read]**. A makes it `Option<bool>`: `None` is no sample, `Some(render)` is a sample.
- The callbacks of a document run between a baseline and its comparison, as all script does **[planned]** (PR 3 §6.2 rule 1, `TurnRender::before_script`), and the answer goes into that document's update flag before phase 9 asks it. So a callback that only moves the focus, scrolls, changes a form control or draws on a canvas is painted by phase 9 of the same call **[read]** `PipelineResult::render_changed` compares each of these. This does not depend on the document having an observer.
- Inside an update the code's order is: canvas sync, focus fixup, style, layout, display list, resize and intersection observations **[read]** `crate::re_render`, `ContentState::re_render`. The specification's is step 16 with its loop, 17, 19, 22. Both differences exist today and stay: the fixup before style (O1 on `#11-focusable-area-being-rendered`), and no loop back after the resize observations (`#11-resize-observer-no-loop-back`).
- The time is taken after the tasks. So a timer task of the same turn has never read a `performance.now()` greater than the time that the callbacks get. This order is the engine's own; the specification does not require it.

**Requests to others** (finding 4). A request that exists before the update is collected where it is today, in phase 4. So a `window.open` with the name of a frame is routed while the frame that the task saw still exists, and a frame navigated by it is registered before the update **[read]** `navigation::route_window_opens`, `iframe::find_iframe_by_name`. What a listener of phase 7 adds is handed on directly after phase 7 (`hand_on_requests` (NEW), the same function without the write of the storage to the disk), because a layout observer of phase 9 can remove the frame that it named; today the events run before phase 4, which gives the same order. What the rest of the script of the update adds is collected in phase 10; today only its `window.open` leaves in the same turn (stage 1a of step 6 **[read]**) and the rest waits for the next turn. This holds for the tab's document; a frame's requests are the last row of §0. An update that an input handler or a message arm runs in step 4 is followed by step 5 of the same turn, so phase 4 collects for it; if the handler's drain replaces the document first, the commit sends what `PipelineResult::unload` returned **[read]**.

`QueuedForOthers` gets the field `focus` (NEW) and `take_pending_focus` is called only in `take_queued_for_others`. Today a focus request is lost if its document is replaced before step 5 **[read]**; with the field the commit of the next document sends it, as it sends the storage changes.

**What an animation listener (A) or a callback (B) asks for, and who collects it.** The events move from the front of step 5 to phase 7:

| A listener, or a callback, … | Collected |
|---|---|
| changes the tree, a style, a canvas, the scroll position, a form control | by phase 9, in the same call |
| requests an animation frame | a listener's: by phase 8; a callback's: at the next opportunity (§1.6) |
| sets a timer | by phase 1 of a later turn; today a listener's timer could fire in the same turn |
| posts a message to its own window | a listener's: at the end of its dispatch, as for every listener today (§8 O8); a callback's: in a later turn (§1.6) |
| posts a message to its parent's window (a frame's script; no other window can be reached today **[read]** `accept_window_message`, `native_iframe_get_content_window`) | by the mailbox at the call; phase 3 of the parent's next turn delivers it, and the wait sees the mail (§1.3) |
| changes storage, asks for focus, calls `window.open` | a listener's: directly after phase 7; a callback's: by phase 10; both in the same turn |
| calls `pushState`, `history.back`, `location.assign` | by phase 11, in the same turn |
| starts a fetch or a socket | by the network; arrivals of a later turn |

### 1.2 A pending callback is a reason for a frame (B)

`PipelineResult::needs_animation_frame` (`crates/shell/elidex-shell/src/animation/frame.rs`) gets one more term behind its visibility check: `runtime.has_animation_frame_callbacks()` (NEW, on `HostDriver`), one emptiness test of the map. Its readers call this one function, directly or through a flag that it fills (verified 2026-12-29 via `git grep needs_animation_frame`), so B changes none of them:

| Reader | Effect of the new term |
|---|---|
| `frame_wanted` (A, §1.3), and through it `idle_wait_timeout` | the wait ends at the next opportunity, and an update at least 16 ms after the last opportunity is one |
| `iframe::any_iframe_needs_animation_frame` | the same for a frame here, or for one elsewhere by its flag |
| the frame thread's condition of `RequestFrame` | the thread asks its parent (§1.5) |
| `tell_wish` | the parent learns that the frame wants frames, or no longer does |

A page without callbacks and effects gets `false` everywhere, so the wait stays at the poll interval. Its whole cost is this one test per question.

### 1.3 One clock, and when an update is an opportunity (A)

**Today** **[read]**: `last_frame` is a local of `run_event_loop`, handed to `pump_turn` and `idle_wait_timeout`; `handle_message` and the `DrainHost` seams cannot reach it. It moves when step 5 renders or a frame elsewhere is admitted. The animation events run on every turn.

**Settled** (PM 4238 with its correction, PM 4239; basis: HTML *update the rendering* step 5 lets the engine leave a document out of an update as a whole, and steps 1, 11, 14 give the events and the callbacks of one update one time; One issue, one way: one clock):

1. **One opportunity = one time**, the same for animation events, callbacks, style and paint: the time that the timeline samples. `Event.timeStamp` is read from the wall clock when the event object is made **[read]** `vm/host/events.rs` and is not that time.
2. **The clock** is `FrameClock` (NEW, `crates/shell/elidex-shell/src/content/frame_clock.rs` (NEW)), a field of `ContentState`: `last_opportunity` (the specification's *last render opportunity time*) and the viewport size at that instant. `pump_turn` and `idle_wait_timeout` lose their clock argument.
3. **One function takes an opportunity**: `ContentState::take_frame_opportunity`, called only at the head of `update_documents` **[planned]**, the only writer of `last_opportunity`. PR 3's writes of the frame time in an update **[planned]** go, and so does the write after `drain_frames` admitted a frame **[read]**.
4. **When.** `frame_wanted(state)` (NEW) holds if a document of this thread needs an animation frame, or a frame elsewhere wants one or has a request noted (§1.5), or a document needs an update (`needs_update` **[planned]**).

```
opportunity = tab visible
              && (viewport changed (§1.4) || (now >= last_opportunity + FRAME_INTERVAL && wanted))
if opportunity {
    last_opportunity = now; viewport = current
    every entry of a frame elsewhere: "has its admission" = false; answer its noted request (§1.5)
    phases 7 and 8
}
```

   So an update 16 ms or more after the last opportunity is itself one, wherever it was asked for: step 5, an input handler, an arm of `handle_message`. Every such caller raises its document's flag first **[planned]**, so `wanted` holds. `idle_wait_timeout` ends the wait at `last_opportunity + FRAME_INTERVAL` while the tab is visible and `wanted` holds; in a hidden tab nothing of `wanted` shortens the wait, a noted request included.
5. **An update less than 16 ms after the last opportunity** takes no time: it paints with that opportunity's values and runs neither events nor callbacks, also directly before a navigation (§1.4). Bringing this paint under the bound is the work of `#11-input-renders-once-per-message`.
6. `frame_clock::now` (NEW) is the only reader of the wall clock for frames, on both kinds of thread; tests set it.

What this closes, in A:

- Input or a timer between opportunities runs no animation event (in B: no callback), and a timer that renders every 5 ms cannot hold the opportunity back, because a paint does not move the clock.
- An update that an observer callback owes is paced: its reason makes the next opportunity due, and taking it moves the clock.
- **A page idle for longer than a transition lasts.** The timeline stands still while nothing is wanted. A class change after the pause, from a timer or from a click, makes an update more than 16 ms after the last opportunity, so that update takes a new time before its style pass. The transition starts at that time plus its delay **[read]** `detect_and_start_transitions` reads the timeline. The same holds for a CSS animation that starts or goes from paused to running, for a frame on this thread (its `needs_update` is a term of `wanted`), and for a frame on its own thread by §1.5.

In B: a callback loop that changes nothing visible is paced by the opportunity it takes, so the wait is 16 ms, not 1 ms for ever.

**Known remainder**: a transition or CSS animation that starts in a paint between opportunities starts up to 16 ms before its style change event; it ends with `#11-input-renders-once-per-message`.

**The wait gets one more reason**: `idle_wait_timeout` returns zero while `WindowInbox::has_mail` (NEW) holds. Today the events run before phase 3, so a message that a frame's listener posts to its parent is delivered in the same turn; from A on it would lie in the mailbox for up to 100 ms. Mail from another thread that arrives during the wait still waits for the poll (§0).

3b's `render_owed` **[planned]** becomes a term of `wanted`, or is already one if PR 3 folded it into the update flag (R3a).

### 1.4 One early opportunity, and none before a navigation (A)

**The size of the viewport changed** (settled, PM 4238): this update cannot wait for the bound and may not paint on its own, so it is an opportunity taken early, and a whole one: phases 7 and 8 run, noted requests are answered, the clock moves, and a hidden tab takes none. The predicate is `pipeline.viewport != frame_clock.viewport`, asked at the head of the update. The `SetViewport` arm fires `resize` and the media query changes as today **[read]**, then calls the update **[planned]**; the head finds the new size. So one early opportunity runs steps 8, 10, 11, 14, 16 to 22 in the specification's order. A size that changed while the tab was hidden is found by the first update after it is shown that asks for an opportunity: that of step 5 (§1.5). Nothing else is early.

**No opportunity for the sake of a navigation** (ruling PM 4265, PM 4266, which takes back the second early opportunity of the last revision; finding 5 showed that a prediction of the drain's result differs from the drain). Basis: the update before a drain of navigation requests follows the ordinary rule of §1.3, and the specification asks for no callback in a document that is being replaced: step 2 of *update the rendering* leaves out a document that is no longer fully active. So the callbacks of a document that is replaced end with it (§1.7), whoever asked for the navigation, and a frame that navigates takes no opportunity either.

### 1.5 Hidden documents and frames on other threads (A)

The contract of the visibility program is used as it is (`docs/plans/2026-12-nested-document-visibility-umbrella.md`). Its slice 2 (L1, `docs/plans/2026-12-nested-document-visibility-changes.md`) changes the same two loops; A changes the answer to `RequestFrame` in a hidden tab from a refusal to a noted request, and L1 is told before the code is written.

**Hidden**: `is_visible` false → not selected, `needs_animation_frame` false, no wake, no opportunity, the early one included. The map is kept. After the document is shown, events and callbacks run once in the next opportunity, with its time; there is no catching up, and "just shown" is no early opportunity.

**The update in the arm of `VisibilityChanged` is never an opportunity**: it is `paint_documents` (NEW), the rest of `update_documents` behind the head, and step 5 of the same turn takes the opportunity. So a frame whose box changed while the tab was hidden gets its `resize` and media query changes (steps 8 and 10) in that paint, before its animation events (step 11), as today. Like today, a transition that starts in that paint starts at the time of the last sample. One pass over all documents for each step is the work of `#11-cross-document-rendering-order`, which comes before PR B.

**The rule for a frame's request**, one function for both places that answer (`OutOfProcessIframe::answer_frame_request` (NEW), called by `drain_frames` where a request is found and by `take_frame_opportunity`):

- The entry holds the request that waits (`frame_requested` (NEW), an `Option` of the generation) and the flag "has its admission for this opportunity" (`admitted` (NEW)). The start of an opportunity clears the flag of every entry. No instant is compared, so two opportunities at one instant are two (finding 3).
- Generation or frame not current → refused at once, as today.
- Tab visible and flag clear → admitted, and the flag is set. **This does not move the clock.**
- Otherwise the request stays noted, and is a term of `frame_wanted` whatever the frame's wish flag says. The next opportunity admits it.

So a frame gets at most one admission per opportunity of its parent, a request that arrives after an opportunity is answered in the turn that finds it, and only taking an opportunity moves the clock.

**The drain** (finding 2). `drain_frames` reads each channel until it is empty **[read]**. A frame whose element was removed gets a refusal before the rescan and asks again at once, and the two threads can keep the drain in that loop, so that the rescan never comes. A: for each entry the drain reads at most the number of messages that the channel held when the drain reached it (`LocalChannel::len`, as step 1 of the turn does for the browser's channel **[read]**). A thread that is gone clears its wish, as today, and its noted request.

**The frame's thread.** The body of the loop of `iframe_thread_main` becomes `FrameThread::turn` (NEW, same file), which takes the longest wait as an argument, so that a test steps it without waiting. `asked` (NEW), the instant at which the request went out, replaces `awaiting_frame`.

1. One message or the timeout. `FrameAdmission` for the current generation clears `asked` and sets a mark for this pass, "admitted" or "refused"; today an admission runs the events on receipt **[read]**. An answer for another generation is dropped, as today.
2. `run_frame_turn`: the tasks.
3. If admitted: one instant; the sample and the animation events; in B the callbacks; the update; send; the thread's own `last_frame` is set. If `sample_frame` refuses the instant, no event and no callback runs, the callbacks stay, and the update is a paint between opportunities.
4. Else, if the thread's own interval has passed, the thread **paints on its own, with no new sample**, when one of these holds: the document is hidden; it owes no visible change (`needs_update` **[planned]** is false; PR 3 still renders then, PR 4 stops it); this pass got a refusal; its request has been out for `FRAME_ANSWER_LIMIT` (NEW) or longer. Otherwise it waits, and **the style pass for the owed change runs in step 3, after the sample** (finding 1).
5. If the document is visible, has no request out, and needs an animation frame or owes a visible change: `RequestFrame`, and `asked` is set. Today the thread asks only when its own interval ends and only for an animation frame **[read]**; so a change after a quiet time is styled against a timeline that stood still, and a request arrives just after the parent's opportunity.
6. `tell_wish`.

- `FRAME_ANSWER_LIMIT` is the poll interval plus one frame interval (116 ms), the longest that a visible parent with nothing to do takes to answer: it finds the request at its next turn, at most one poll interval later, and if the entry has its admission, the next opportunity is at most one frame interval after. With the wake of §0 the poll interval leaves this sum (R8).
- A paint of step 4 uses the values of the last sample, like a paint between opportunities in the tab. Main renders every 16 ms with that same stale time **[read]**, so a parent that is busy, hidden without the thread knowing yet, or gone gives nothing worse than main: after the limit the thread paints at its own interval again. **Remainder**: a transition that starts in such a paint starts at the stale time, as every transition in such a frame does today; §8 O9.
- **Remainder, the first change after a quiet time** (PM 4271): the request and the picture each wait for the parent's poll, so that picture can come up to one poll interval (100 ms) later than on main. It cannot be seen while a frame thread's picture does not reach the tab. Receiver: display list PR 4, with the condition that PR-5 of the webcrypto umbrella has landed first, or that the parent's wait is one frame interval while the picture of an admitted frame is outstanding.
- A refusal lets the thread ask again in the same pass; the parent reads that request in its next turn at the earliest, so the two cannot spin.
- **Navigated between request and answer**: the generation differs and the answer is dropped. Today a navigation of the thread clears `awaiting_frame`, so that the new document asks for itself **[read]**; in A it clears `asked`.
- The time of a frame elsewhere is its own instant at the admission, not the parent's: its timeline has its own origin.

### 1.6 The run (B)

`HostDriver::has_animation_frame_callbacks(&self) -> bool` (NEW) is a peek and needs no bracket. `HostDriver::run_animation_frame_callbacks(&mut self, now_ms: f64)` (NEW) assumes a bound bracket, which `PipelineResult::run_animation_frame_callbacks` opens; if the map is empty, the pipeline method returns before it opens a bracket or takes a baseline. On return every callback that was in the map at entry has run or was cancelled. If the task turn is refused, nothing runs and the map is unchanged.

Steps, inside `VmInner::run_in_task_turn` (NEW, `vm/host/pending_tasks.rs`): enter the task turn, do the work, `drain_tasks` unless the turn was cancelled, leave. `enter_task_turn` and `drain_tasks` are private to that file and leaving is a bare assignment today **[read]**. `deliver_arrivals` uses the new function too, with its order kept: its work is the network tick, a drain and the workers' messages, and the shared tail is its second drain **[read]**.

1. Copy the registrations that are in the map now, in order (§1.7).
2. For each: if the map still has it, remove it, root the function and call `VmInner::invoke_callback` (exists) with `this` = `undefined` and one Number, the time.
3. On an exception: `VmInner::report_exception` (exists), then go on. Stop if the turn was cancelled.

| Question | Answer | Why |
|---|---|---|
| Requested during the run | runs in the next opportunity | its registration is not in the copy |
| Cancelled during the run | does not run | the map is asked again for each registration |
| Microtasks | run after each callback, before the next one | `invoke_callback` does the checkpoint when no script is below it **[read]**; HTML's *clean up after running script* |
| A message posted to the own window | delivered in a later turn | "Tasks that wait" below |
| Tasks of other sources | run after the last callback and before the paint | they cannot wait yet, see below |
| Exception | reported, the others still run | *invoke* with "report". The report is text on the diagnostic output today; the `error` event is the open slot's |
| A navigation asked for in a callback | staged, applied in phase 11; the later callbacks of this opportunity still run | as for every script |
| A callback requested shortly before a navigation | never runs, if the document is replaced before the next opportunity | §1.4, §1.7 |
| Nested run | cannot happen | no callback pumps a turn: `prompt()` returns null at once **[read]** `window_dialogs.rs`, 3b's unload prompt waits for the answer only **[planned]**, and nothing in the run reads the network. Entries leave the map before the call |

**The time** is the document timeline's current time after phase 7, converted from seconds with the expression of `performance.now()` (`as_secs_f64() * 1000.0`). The shell makes the timeline with the engine's time origin (`ElidexJsEngine::time_origin`, a method of the engine type, not of `HostDriver` **[read]**), which is also the origin of `performance.now()`. So a document's callbacks of one opportunity all get one value; it is not greater than any `performance.now()` read in a callback; two documents that share an opportunity get different numbers, each from its own origin; and the style pass of phase 9 samples effects at the same time. The value is not coarsened (`#11-high-resolution-time-not-coarsened`).

**Tasks that wait** (finding 6). A task turn puts three kinds of task into `deferred_tasks`: a message to the own window, a `selectionchange` past the limit of 16 in one turn, and a rejection notification queued while notifications run **[read]** `TaskTurn::defers`. `begin_task_turn` takes them in; every `settle_tasks_and_reactions` starts with it, and `ScriptEngine::drain_reactions`, which ends every event dispatch and most brackets of the shell, calls that **[read]**. So today a message that waits is delivered by the next bracket's end, wherever that is. Three such ends stand inside an update **[read]**: the end of each event dispatch (between two animation events; in the focus fixup); `deliver_records_and_drain` in `crate::re_render`, before style, when the session has records; `deliver_layout_observations`, after the list. A callback's message would be delivered by one of them in the same update. In the last case the handler's change is not in the picture, and for a document without an observer no baseline is taken there **[planned]** (PR 3 §6.2 rule 1), so a handler that only changes a form control would not be painted later either.

The rule of B: **tasks that wait are taken in only where a task turn starts; the end of a bracket takes in nothing.**

- `drain_reactions` becomes `run_in_task_turn` with no work: the checkpoint, the tasks queued in this bracket, custom element reactions. One change in the VM, for the three places and for every other bracket.
- A task turn starts, with the intake, at the head of the timers' drain in phase 1 and at each timer's own checkpoint, as today **[read]** `ElidexJsEngine::drain_timers_with_activity`; and at `HostDriver::run_queued_tasks` (NEW), which `PipelineResult::run_queued_tasks` calls in place of an empty record delivery (the mailbox delivery of phase 3, and hosts between turns). The VM's own boundaries keep it: the end of a script's evaluation, the `hashchange` step, the worker loop. None stands inside an update (R7).
- **A task does not overtake a waiting one of its source** (added 2026-12-29, found while B was written). A listener outside a task turn posts a message while an older one waits; the bracket's end would deliver the newer one first. The processing model takes the first task of a queue (HTML §8.1.7.3, step 2.3), so `queue_task` puts a window message behind a waiting window message, and a rejection notification behind a waiting one, whatever the turn is.
- `run_queued_tasks` starts with a microtask checkpoint, as the empty record delivery that it replaces ended with one: `has_queued_tasks` counts a rejected promise that no checkpoint has seen yet, and only a checkpoint turns it into a task.
- `PipelineResult::sync_dirty_canvases`, the first thing in a render, loses its `drain_reactions`: the canvas sync runs no script, and its drain could run a `selectionchange` listener between the callbacks and style.

What stands later by this: a message that a network or worker callback posts to its own window in phase 1 is deferred by `deliver_arrivals` **[read]**. Today the next bracket's end of the same turn takes it in, the canvas sync of the render among them. After B phase 1 of the next turn takes it in, inside that turn's baseline, and the wait before that turn is zero: `next_timer_deadline` and `has_queued_tasks` count `deferred_tasks` **[read]**. The doc comment of `run_turn` says this today.

**Tasks of other sources.** The specification puts all of them after the update. Here a bracket's end (`Vm::unbind`) clears the selection **[read]**, so its task would have nothing to deliver to in the next turn; the IndexedDB tables and the cache handles stay since #1556, but which of their tasks may wait is `#11-vm-task-turn-remaining-sources`' question. So every bracket runs them before it ends, and the run follows that rule. When `#11-vm-task-turn-remaining-sources` lets them wait, the callbacks get it without a change here.

### 1.7 State and lifetime (B)

`AnimationFrameCallbacks` (NEW), one per VM. The specification's map is ordered and the run takes its keys in that order **[webref]**; a map ordered by handle number is wrong once the number wraps (finding 8). The workspace has no insertion-ordered map **[grep]** `indexmap`, so the order is a second number:

- `by_registration: BTreeMap<u64, (u32, ObjectId)>`: the registration number, counted up for each request and never reused, gives the order; the value is the handle and the function.
- `by_handle: HashMap<u32, u64>`: for `cancelAnimationFrame` and for "is this handle in use".
- `last_handle: u32`, `last_registration: u64`.

The module, the field, its line in the roots and its clear are behind `feature = "engine"`, as `vm/host/window.rs` is **[read]**.

- The first handle is 1. The counter is separate from the timers' counter, so `clearTimeout` never removes a callback.
- The specification's number has no upper bound; the return type is `unsigned long`. At 2^32 the handle wraps and passes over 0 and over handles in use. This is VM-defined. The order of the run does not depend on it.
- The run copies registrations, not handles. So a handle that is cancelled during a run and given out again in the same run (possible only across the wrap) names a new registration, which is not in the copy and waits.
- **Lifetime: class 2, document** (the "Wrapper-lifetime taxonomy" in `crates/script/elidex-js/src/vm/lifecycle.rs`). The end of a bracket (`Vm::unbind`) keeps the map: a request in one turn and its call in the next is the normal case. `Vm::release_document_state` empties it, in the unconditional part. The map holds no entity, so nothing about another World applies to it.
- **A document that ends.** No step of the specification empties the map. A document that is destroyed is no longer fully active, so step 2 of *update the rendering* leaves it out and its callbacks never run. Emptying the map at release is the VM's way to say the same and to drop the roots.
- **Collection**: every function in the map is a root, beside the timer queue in `vm/gc/roots.rs`. The function that is running has left the map, so the run roots it with `push_temp_root` for the call and the checkpoint.

### 1.8 Not in the timer heap

The timers' heap is ordered by due instant; its entries wake the loop at that instant, run from `run_turn` as separate tasks, take `this` = the global object, are called with `call` and print their errors **[read]**. A frame callback has no due instant, must not run in `run_turn`, takes `undefined`, is invoked with `invoke_callback`, and all of one opportunity's callbacks belong to one task. The two share only the wait of the loop.

### 1.9 Why not workers

The specification runs a dedicated worker's callbacks in the worker's own event loop, and only if the worker is *supported*, that is, if its owners lead to a document. The worker would have to know its owner's visibility and pace. `ParentToWorker` has two messages, a posted message and shutdown, and the worker loop polls every 16 ms with no idea of either **[read]**. So the two names are **absent** on worker globals, and a page's test for them gives the right answer.

### 1.10 What `requestIdleCallback` needs from this

The deadline of an idle period is the least of: its start plus 50 ms, the earliest timer, and, if a render is pending, the last opportunity plus one frame interval **[webref]** (HTML §8.1.7.3 step 5.2). §1.3 gives the last opportunity and `frame_wanted` gives "a render is pending". It enters neither PR.

### 1.11 Conversions and where the operations are (B)

- `requestAnimationFrame(callback)`: no argument → `TypeError` (Web IDL §3.6, the argument count); a value that is not callable → `TypeError` (Web IDL §3.2.19). Nothing is stored and no counter moves.
- `cancelAnimationFrame(handle)`: no argument → `TypeError`. Otherwise `to_uint32` (exists in `vm/coerce.rs`), which is Web IDL's modulo conversion: `NaN` and `-0` give 0, `2^32 + 1` gives 1. The timers' own conversion saturates and is not reused. An unknown handle does nothing.
- "Not supported" (step 1 of both) is never true for a `Window`, so no `NotSupportedError` path is written.
- **Both go into `WINDOW_METHODS`, like every other operation of `Window`** (ruling PM 4265, PM 4266; basis One issue, one way). Web IDL §3.7.7 makes the regular operations of a `[Global]` interface properties of the object itself **[webref]**; the engine puts all of them on `Window.prototype`, writable, configurable and not enumerable **[read]** `register_window_prototype`, `PropertyAttrs::METHOD`. So a bare call works, and `Object.hasOwn(window, 'requestAnimationFrame')` is false where the specification gives true: a defect against the specification, for all operations at once; receiver `#11-webidl-global-interface-members-own` (L3, 2027-03-31).
- **Receiver.** `require_window_receiver` is written for the getter and setter of an attribute (Web IDL §3.7.6) and is called by accessors only; no operation of `WINDOW_METHODS` calls it **[grep]**. So the two operations, like `scrollTo` or `postMessage`, accept any `this` and act on the VM's own window. Its doc comment names the receiver, `#11-vm-host-receiver-brand-check-unification`.
- `tests_global_object_record.rs`: the names enter **none** of its lists. Every list for a window there is of own properties of the global object, and `OPERATIONS` is checked against `Object.keys(globalThis)` **[read]**; operations of `WINDOW_METHODS` are neither. The worker lists must not get them (§1.9). The VM test of B pins the place instead (§4).

### 1.12 Layering, and what B adds to A

| Responsibility | Layer | PR |
|---|---|---|
| The clock, when an opportunity is taken, which documents, in which order, the rule for a frame's request | shell: `content/frame_clock.rs` (NEW), `content/iframe/render.rs`, `content/iframe/thread.rs`, `content/iframe/mod.rs` | A |
| Frame time | `DocumentTimeline` component on the document (`elidex-css-anim`), unchanged | — |
| "Has callbacks", "run them at this time", "start a task turn" | `HostDriver`, three methods, no engine type in them. A adds none | B |
| Map, copy, invoke, report, roots; the one entry into a task turn | the VM: `vm/animation_frame.rs` (NEW) beside `vm/natives_timer.rs`; `vm/host/pending_tasks.rs` | B |
| Argument conversion | two native functions behind `WINDOW_METHODS` | B |

| Function of A | What B adds |
|---|---|
| `PipelineResult::needs_animation_frame` (exists) | one term (§1.2) |
| `frame_wanted`, `idle_wait_timeout`, `tell_wish`, the condition of `RequestFrame` | nothing; they read the function above |
| `run_document_frames` | the second pass over the documents that took the sample: one call each |
| `FrameThread::turn`, step 3 | one call between the events and the update |
| `FrameClock`, `take_frame_opportunity`, `answer_frame_request`, `drain_frames`, `collect_for_others`, `advance_animation_frame` | nothing |

The map and its run stay in the VM: the algorithm is about 15 lines over function handles, has one user and no ECS state, so a crate like `elidex-api-observers` would hold nothing but two counters.

Pattern translation: a list of observers called by a refresh driver → predicates over present state, asked at the wait and at the head of an update, plus one phase. No document registers itself and none has to be removed from a list.

## §2. Coupled invariants

| Axis | Invariant | PR |
|---|---|---|
| **T** time | one sampled value per document and opportunity, the same for events, callbacks, style and paint; never ahead of `performance.now()` | A; callbacks B |
| **O** order | all events → all callbacks → style → paint, no timer, arrival or waiting message in between | A; callbacks and waiting messages B |
| **P** pace | regular opportunities at most once per `FRAME_INTERVAL`; a wanted one is always taken; an unwanted one never wakes. The early opportunity is outside the bound | A |
| **V** visibility | hidden or not admitted → not run, not lost | A |
| **L** lifetime | the map lives from request to document release and holds roots exactly that long | B |
| **M** map | each registration runs at most once, in request order; live cancel; new requests wait | B |
| **E** early opportunity | a changed viewport size is a whole opportunity, and nothing else is early | A |
| **F** frames elsewhere | at most one admission per entry and opportunity; only taking an opportunity moves the clock; only an admission moves the frame's timeline | A |

Every pair:

| Pair | Where they meet | Kept by |
|---|---|---|
| T × O | a task between callbacks and style could move the clock | phases 6 to 9 are one call with one instant; the canvas sync runs no task; no bracket's end takes in a waiting task |
| T × P | an update between opportunities | takes no sample and paints the last opportunity's values; remainder: a transition starts up to 16 ms early (§1.3) |
| T × V | after a hidden period | the timeline stood still; the time is that of the opportunity that runs |
| T × L | a new document in the same frame element | new VM, new origin, new timeline, new map |
| T × M | requests made in an opportunity | get the next one's value, strictly greater: `sample_frame` refuses an instant that is not later, and the document is then left out |
| T × E | two sizes at one instant | two opportunities; the second takes no sample, runs nothing for that document, and its callbacks stay |
| T × F | whose time a frame elsewhere gets | its own instant at the admission; one for its events, callbacks, style and paint. A render without an admission takes no sample |
| O × P | a paint between opportunities | runs style, observers and paint in their order, and no step 11 or 14 |
| O × V | parent visible, frame hidden | the frame is not in the selection; the parent's order is unchanged |
| O × L | parent's listener or callback removes the frame element | fixed selection; the release is in the rescan after the list |
| O × M | callback posts a message to its window | waits for the start of a task turn, in a later turn; the wait ends at once |
| O × E | the events of the size change | `resize` and media changes in the arm, directly before the head |
| O × F | a frame elsewhere against the parent's documents | in its thread: tasks, events, callbacks, render in one block; no order against the parent (`#11-cross-document-rendering-order`) |
| P × V | hidden page with a callback loop, or with a noted request | the visibility check comes first, so no wake and no opportunity |
| P × L | last callback's document goes away | the map is empty after release; a noted request and the wish end with the entry or with the thread |
| P × M | callback loop that changes nothing | the clock moves when the opportunity is taken, not when something is painted |
| P × E | a window drag sends sizes every 5 ms | each is an opportunity; the rate is that of the sizes, by decision |
| P × F | the request must be there for the parent's next opportunity | the thread asks right after its run; found while the entry's flag is clear → admitted, else noted and a wanted frame. No answer within the limit → the thread paints on its own |
| V × L | hidden, then navigated | the release empties the map; showing the new document runs nothing old |
| V × M | cancel while hidden | the map is live; an emptied map no longer wants a frame |
| V × E | a size change in a hidden tab | no opportunity; the size is compared again at the first update after showing |
| V × F | request while the tab is hidden | stays noted and does not shorten the wait; the first opportunity after showing admits it |
| L × M | release while registrations are copied | releases do not happen in the bracket; if one did, the live lookup finds nothing and the cancelled turn stops the run |
| L × E | a document replaced right after a size change | its callbacks ran in that opportunity or end with it; there is no opportunity for the sake of a navigation |
| L × F | thread navigated between request and answer; thread gone | the generation differs and the answer is dropped; a removed entry or a closed channel takes the noted request with it |
| M × E | the run in an early opportunity | the same run: each registration once, new requests wait |
| M × F | not admitted, or admitted at an instant that the timeline refuses | nothing runs, the thread's map is kept |
| E × F | early opportunities and waiting frames | each one clears every entry's flag and answers every noted request, also at an instant equal to the last one, so a drag does not starve a frame |

## §3. Spec coverage map

The first word of the Touch column is the PR.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.12 Animation frames | `requestAnimationFrame` steps 2 to 6 | map, counter, return | B: native function (NEW) | ✓ | yes |
| WHATWG HTML §8.12 Animation frames | `cancelAnimationFrame` steps 2, 3 | known, unknown handle | B: native function (NEW) | ✓ | yes |
| WHATWG HTML §8.12 Animation frames | step 1 of both, *supported* | `Window`: always true | none | partial: worker globals have neither operation (§1.9) | no |
| WHATWG HTML §8.12 Animation frames | *run the animation frame callbacks* steps 1 to 3 | present, removed meanwhile, throws; keys in map order | B: `run_animation_frame_callbacks` (NEW) | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | the steps in parallel, 1 to 3 | wait for an opportunity; set the last render opportunity time; queue the update | A: `idle_wait_timeout`, `take_frame_opportunity` (NEW) | partial: no separate task; the time is read when the update starts | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, steps 1 to 3 | time, order, hidden | A: `run_document_frames` (NEW) | partial: a frame on its own thread is outside the list and has its own time | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 4 | callbacks pending → not removed | B: `needs_animation_frame`; A: `frame_wanted` (NEW) | partial: the question is asked for the thread; a visible document that the step would remove is still in the opportunity, its timeline takes the sample and nothing else runs for it | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 5 | the 16 ms bound; the early one | A: `take_frame_opportunity` (NEW) | partial: a paint between opportunities, `#11-input-renders-once-per-message` | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, steps 6, 7, 12, 13, 18, 20, 21, 23 | reveal, autofocus, fullscreen, lost canvas context, view transitions, two timings, top layer | none | not touched; whether each exists was not searched | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 8 | viewport size changed | A: `SetViewport` arm, then the early opportunity | partial: fired for the tab's document only | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 9 | scroll | none | no: no code fires `scroll` at a document; `#11-document-scroll-event-not-fired` | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 10 | with a size change; without one | A: `SetViewport` and `SetDeviceFacts` arms | partial: without a size change the events fire in the arm and the update follows by the rule of §1.3, so they can come outside an opportunity | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 11 | all documents before step 14 | A: `run_document_frames` (NEW) | partial: the order holds over the documents of one thread; a frame on its own thread runs the step in its thread | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 14 | all documents | B: the second pass of `run_document_frames` | partial: as step 11; the argument is not coarsened (last row) | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 16 with its loop | style and layout; ResizeObserver; again | none: `style_and_layout`, `deliver_layout_observations` | partial: one pass; the observations are delivered after the list and nothing loops back, `#11-resize-observer-no-loop-back` | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 17 | focus fixup | none: `focus_fixup` | partial: runs before style; O1 on `#11-focusable-area-being-rendered` | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 19 | intersection observations | none: `deliver_layout_observations` | partial: the time of its entries is not the frame time and is outside axis T | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering, step 22 | at an opportunity; between two | none: the rest of `update_documents` **[planned]** | partial: as step 5 | no |
| WHATWG HTML §8.1.7.3 Processing model | the task steps: a queued task runs in a later task | a message to the own window from a callback; from a listener | B: `run_in_task_turn` (NEW), `drain_reactions` | partial: a listener's message runs at the end of its dispatch (§8 O8); tasks of other sources run in the bracket (§1.6) | yes |
| WHATWG HTML §8.1.4.4 Calling scripts | *clean up after running script* | empty stack → checkpoint | B: `invoke_callback`, unchanged | ✓ | no |
| WHATWG HTML §8.1.4.6 Runtime script errors | *report an exception* | callback throws | B: `report_exception`, unchanged | partial: own slot | yes |
| WHATWG HTML §6.2 Page visibility | *visibility state* | hidden, visible again | A: unchanged predicate | ✓ | no |
| WHATWG HTML §7.5.10 Destroying documents | *destroy a document* | no step names the map (§1.7) | B: `release_document_state` | ✓ | no |
| Web IDL §3.12 Invoking callback functions | *invoke* | `this` undefined, one argument, "report" | B: `run_animation_frame_callbacks` (NEW) | partial: "report" ends in `report_exception`, which is the row above | yes |
| Web IDL §3.2.4.6 unsigned long | conversion | modulo 2^32 | B: `to_uint32` | ✓ | yes |
| Web IDL §3.2.19 Callback function types | conversion | not callable → `TypeError` | B: native function (NEW) | ✓ | yes |
| Web IDL §3.6 Overload resolution algorithm | argument count | missing argument → `TypeError` | B: both native functions (NEW) | ✓ | yes |
| Web IDL §3.7.7 Operations | where the property is; the receiver | `[Global]`: on the object itself | B: `WINDOW_METHODS` | no: on `Window.prototype`, no receiver check (§1.11) | yes |
| Web Animations 1 §4.4 Animation Frames | *update animations and send events* | before callbacks, at the opportunity's time | A: `advance_animation_frame` | partial: unchanged steps; a frame on its own thread as in steps 1 to 3 | no |
| CSS Transitions 1 §3 Starting of transitions | start time = the time of the style change event plus the matching delay; for a reversed transition a negative delay is scaled by the reversing shortening factor | at an opportunity; in a paint between two | A: `detect_and_start_transitions`, unchanged | partial: up to 16 ms early in a paint between opportunities (§1.3); the reversing branch is not touched | no |
| CSS Animations 1 §4 Declaring Animations | start time; §4.6 paused → running | at an opportunity; in a paint between two | A: `sync_css_animations`, unchanged | partial: as the row above | no |
| High Resolution Time §4 Time Origin | *relative high resolution time* is coarsened | the callback's argument | none | no: the engine coarsens no clock; `#11-high-resolution-time-not-coarsened` | no |

**Breadth**: K=6, M=32, which the preflight calls a split by default. **Split decision: two PRs, A and B (ruling PM 4265, PM 4266).** The line between them is the one the code has: A changes the shell only and can be shown by animation events, samples and admissions; B adds the VM part and one pass. Each PR is whole: A is the clock for everything that exists today, B is the operation on that clock. A third cut was not made: the clock and the events of A cannot be shown right separately (without the events nothing observes the opportunity), and the map, the run and the rule for waiting tasks of B meet in one function, `run_in_task_turn`. Of the 32 rows 12 name a step that neither PR touches or a difference that exists today; they are in the table because the review asked where each step stands. A touches axes T, O, P, V, E, F and B touches T, O, L, M.

### §3.1 User-input touch audit

- Page input (B): one function and one number. The function is only checked for being callable and later called. The number passes `to_uint32`, which can run page code (`valueOf`); it runs before the map is touched.
- A page decides how many callbacks it holds. Each is two map entries and one root, as with timers. No limit is set, as for timers.
- A callback that runs long blocks its thread, as every script does. A run has a fixed length: requests made in it wait.
- A page cannot cause an early opportunity: it cannot change the viewport size, and a navigation gives none.
- A frame on another thread sends requests (A). The parent reads a bounded number of messages per turn, admits one request per opportunity and keeps at most one noted per entry, so a frame can neither hold its parent in the drain nor make it take opportunities faster than the bound: a noted request only makes the next regular one due.

## §4. Tests

"Red if" names the wrong version that the test must fail against **[predicted]**. Where a test of B would be red on main only by a `ReferenceError`, the check against the named partial version is part of the work: put the named piece back, see it red.

**No test waits.** Shell tests step `pump_turn_within` with a wait of zero (it becomes visible to the tests of `content`; `pump_turn` waits up to the poll interval **[read]**) and `FrameThread::turn` with a wait of zero, both loops on one thread, in lockstep, and set `frame_clock::now`. Timers and `performance.now()` read the wall clock, not the frame clock **[read]** `drain_timers_with_activity`, `native_performance_now`. So a test that needs a timer "at +10 s" sets the frame clock and queues a timer with delay 0 at that point, and a test that compares a frame time with `performance.now()` leaves the frame clock on the wall clock.

### PR A, shell: `crates/shell/elidex-shell/src/content/frame_opportunity_tests.rs` (NEW), through `build_test_content_state`

| Test | Shows | Red if |
|---|---|---|
| `a_due_timer_runs_before_the_opportunity` | trace: timer, then `animationstart`, in one turn | the events at the front of the turn, as on main |
| `events_run_only_at_an_opportunity` | turns at 5, 10 and 15 ms: no animation event and the timeline's time unchanged; at 16 ms both move | events on every turn, as on main |
| `paints_do_not_hold_the_opportunity_back` | timers render at 5, 10 and 15 ms (`RENDER_PASSES` 3); the turn at 16 ms takes the opportunity | a clock moved by a paint |
| `an_update_between_opportunities_keeps_the_time` | a click 5 ms after an opportunity paints its change; a running animation's value did not move; no animation event | a sample on every update |
| `a_transition_after_an_idle_pause_runs_its_full_length` | clock +10 s, then a class with `transition: 1s 200ms`, set by a timer and, in a second run, by a click in step 4: start value in that picture and at +200 ms, between the two at +700 ms, end value at +1.2 s, then `transitionend`. For the tab's document and for a frame here | a start read from a timeline that stood still; an opportunity taken in step 5 only; a delay that is dropped |
| `a_paused_animation_resumes_after_an_idle_pause_without_a_jump` | clock +10 s, `animation-play-state` to running: the value continues from where it stood | the same |
| `an_observer_that_always_changes_its_document_is_paced` | a `ResizeObserver` callback that resizes its target: one update per 16 ms of set clock, wait `FRAME_INTERVAL` | an owed update that does not move the clock |
| `a_page_that_wants_nothing_takes_no_opportunity` | turns over 1 s of set clock: `last_opportunity` unchanged, wait `DEFAULT_POLL_INTERVAL` | an opportunity whenever the interval has passed |
| `a_hidden_tab_takes_no_opportunity` | hidden, with a running animation and a new viewport size: no event, poll interval; shown: the next update is the opportunity | an early opportunity in a hidden tab |
| `a_new_viewport_size_is_an_opportunity_at_once` | a size 5 ms after an opportunity: trace `resize`, animation event; the clock moved; one picture | a paint on its own |
| `sampled_and_painted_are_told_apart` | a document with a timeline and no effect: `Some(false)`; the same instant again: `None` | one `bool` |
| `a_removed_frame_finishes_the_opportunity_in_progress` | the parent's listener removes the element: the frame's listener runs exactly once in this opportunity and never after the rescan | a selection read again between documents |
| `a_frames_listener_message_reaches_the_parent_in_the_next_turn` | a frame here posts to its parent in an animation listener: `idle_wait_timeout` is zero and the next turn delivers it. From a frame on another thread the parent's next turn delivers it (the wait across threads is PR-5's) | no mailbox term in the wait |
| `a_frame_that_is_shown_again_gets_its_new_size_before_its_events` | the page makes a frame wider while the tab is hidden; shown: trace of the frame `resize`, `change`, animation event | an opportunity taken by the update that shows the tab |
| `a_named_frame_that_disappears_in_the_update_was_navigated_before` | a timer, and in a second run an animation listener, calls `window.open(url, 'f')`; the update's `ResizeObserver` callback removes frame `f`: the frame was navigated, no `OpenNewTab` is sent | the collection moved behind the update; none between the events and the update |
| `what_the_updates_script_queues_leaves_in_the_same_turn` | an animation listener writes storage and calls `window.focus()`: `StorageChanged` and `FocusWindow` are sent before the turn ends | no second collection |
| `a_focus_request_survives_the_replacement_of_its_document` | a click handler calls `window.focus()` and `location.assign`: `FocusWindow` is sent | the focus request outside `QueuedForOthers` |

### PR A, frame on another thread (same file, with the channel harness of `visibility_tests.rs`)

| Test | Shows | Red if |
|---|---|---|
| `an_owed_change_asks_for_an_admission` | a timer in the frame sets a class: `RequestFrame` is sent and no picture before the answer; admitted: one picture with the change | a render at the thread's own interval |
| `a_transition_in_a_frame_elsewhere_after_an_idle_pause_runs_its_full_length` | 10 s quiet, then a timer sets a class with a 1 s transition: start value in the admitted picture, between the two at +500 ms, end value at +1 s, `transitionend` after that | the style pass in a render without an admission |
| `a_frame_paints_on_its_own_when_no_answer_comes` | a visible frame owes a change and the parent is not stepped: no picture before `FRAME_ANSWER_LIMIT`, one at the first interval after it, and the timeline's time did not move | a thread that waits for ever; a sample without an admission |
| `a_running_animation_in_a_frame_elsewhere_gets_every_opportunity` | N opportunities of the parent give N samples, not N/2; input to the parent between them gives no admission and does not move the clock | the request left to the thread's interval; an admission that moves the clock |
| `a_slow_parent_admits_once_per_turn` | the parent runs a task of 50 ms of set clock in each turn: one opportunity and one admission per turn; the answer is sent in phase 2 when the entry's flag is clear | an answer only at the opportunity; two admissions for one opportunity |
| `a_window_drag_does_not_starve_a_frame_elsewhere` | sizes every 5 ms for 100 ms and a running animation in the frame: one admission per size that found a request | early opportunities that answer no request |
| `two_sizes_at_one_instant_admit_twice_and_sample_once` | two sizes with the clock unchanged and a new request between them: two admissions; the frame's second pass runs no event | an admission told by its instant |
| `a_request_noted_without_a_wish_is_still_answered` | `WantsAnimationFrame(false)` after a noted request: the next opportunity is due and answers | a wanted frame read from the flag alone |
| `a_request_in_a_hidden_tab_waits_and_is_answered_after_showing` | hidden: no answer, wait `DEFAULT_POLL_INTERVAL`; shown: the next opportunity admits | a refusal while hidden, as on main; a noted request that ends the wait while hidden |
| `an_admitted_frame_runs_events_and_sends_that_picture` | admitted: events, then one picture, one time for both | events on receipt; the render left to the interval |
| `the_drain_reads_what_the_channel_held` | a hook puts a new request into the channel after each read, 100 times, for an entry whose element was removed: one refusal is sent and the drain returns | a drain that reads until the channel is empty |
| `a_thread_that_is_gone_leaves_no_wish_and_no_request` | the channel closes with a request noted: `frame_wanted` is false and the wait is the poll interval | a noted request that outlives its thread |
| `a_refusal_and_an_answer_for_an_old_generation_differ` | a refusal for the thread's generation: the thread paints on its own and asks again in that pass. An admission for the generation before a navigation: dropped, no event, and the new document's own request is out | one path for both |

**Existing tests whose expectation changes in A** (checked against the base):

- `hidden_document_does_not_drain_events` (`content/event_loop.rs`): its expectation stays. The content state of a test has taken no opportunity yet, and a hidden tab takes none, so the turn that shows the document is the first opportunity and sends `animationstart` at once.
- `parent_animation_listener_reorder_takes_effect_next_frame` (`iframe/lifecycle/tests.rs`): two turns directly after each other must both be opportunities; the test sets the clock on before each.
- The admission test of `visibility_tests.rs` expects a refusal at once in a hidden tab **[read]**; it becomes `a_request_in_a_hidden_tab_waits_and_is_answered_after_showing`.
- No change expected **[predicted]**: `a_frame_thread_tells_each_change_of_its_wish_once` (`picture_tests.rs`), `device_facts_tests.rs`. Tests that call `advance_animation_frame` themselves pass their own instant and read the new answer.
- Every caller of `pump_turn` (17 files) and of `idle_wait_timeout` (9 files) loses the clock argument (verified 2026-12-29 via `git grep -c 'pump_turn('`, `git grep -c 'idle_wait_timeout('`); the ones that set `last_frame` set the clock.

### PR B, VM: `crates/script/elidex-js/src/vm/tests/tests_animation_frame.rs` (NEW)

| Test | Shows | Red if |
|---|---|---|
| `handles_start_at_one_and_grow` | 1, 2, 3; not shared with `setTimeout` | a shared counter |
| `callbacks_run_in_request_order_with_one_time` | order, equal argument, `arguments.length` 1, `this` undefined in a strict function | `this` = global as for timers |
| `a_request_in_a_callback_waits_for_the_next_run` | the second run calls it | iterating the live map |
| `cancel_in_a_callback_stops_a_later_one` | the later one never runs | calling from a copy of the functions |
| `the_running_callback_has_left_the_map` | a native of the test, called from the callback, finds the map without the running registration | an entry removed after its call |
| `handles_wrap_past_zero_and_keep_request_order` | with `last_handle` set to 2^32 - 2 and handle 1 in use: the next handles are 2^32 - 1 and 2; the run calls the three in request order; each can be cancelled by its number | a map ordered by handle; a wrap onto 0 or onto a handle in use |
| `a_handle_reused_after_a_cancel_waits_for_the_next_run` | across the wrap, a callback cancels a later handle and a request gets that number again: it does not run in this run and runs in the next | a copy of handles |
| `an_exception_is_reported_and_the_rest_runs` | one report (`report_count`), next callback ran | `?` in the loop; an error that is not counted |
| `microtasks_run_between_callbacks` | trace `a, a-micro, b` | `call` in place of `invoke_callback` |
| `a_posted_message_waits_for_the_start_of_a_task_turn` | not delivered in the run's bracket, not by a following event dispatch and not by a following `drain_reactions`; delivered by `run_queued_tasks`; `next_timer_deadline` is already due | a run outside a task turn; an intake at a bracket's end |
| `a_task_does_not_overtake_a_waiting_one_of_its_source` | a callback's message waits, a click listener posts another: the next turn delivers both in order; the same for two rejection notifications | a rule that looks at the turn only |
| `a_turn_notifies_about_a_promise_rejected_before_it` | a promise rejected with no checkpoint after it: `run_queued_tasks` ends it and `has_queued_tasks` is false | no checkpoint at the start |
| `an_indexeddb_request_made_in_a_callback_settles` | `success` fires, though the bracket ends right after the run | `drain_tasks` left out |
| `a_refused_task_turn_keeps_the_callbacks` | a run on a VM with a window and no bound DOM calls nothing and the map is unchanged | a run that ignores the refusal |
| `arguments_are_converted_as_web_idl_says` | `2^32 + h` cancels `h`; `NaN` cancels nothing; a missing or uncallable argument throws `TypeError` and leaves the next handle unchanged | the timers' saturating conversion |
| `the_operations_stand_with_the_other_operations_of_window` | own properties of `Window.prototype` with the descriptor of `scrollTo`; not own on `globalThis`; a bare call works | a second place for these two |
| `pending_and_running_callbacks_survive_collection` | a collection before the run, and one in the running callback after it dropped every reference | no root for the map; no temporary root |
| `a_request_survives_unbind_and_ends_at_release` | runs in a second bracket; after `release_document_state` both maps are empty | clear at unbind; no clear at release |
| `worker_globals_do_not_have_the_operations` | `'requestAnimationFrame' in self` false in both worker kinds | registration with the timers |

### PR B, shell: `crates/shell/elidex-shell/src/content/animation_frame_callback_tests.rs` (NEW)

| Test | Shows | Red if |
|---|---|---|
| `end_listener_is_seen_by_the_same_opportunitys_callback` | **acceptance (a)**: a flag set in `animationend` is read by the callback of that opportunity | callbacks before events |
| `style_reads_the_callbacks_change_at_the_same_time` | **acceptance (b)**: a class set in the callback is in this turn's display list, and an effect running beside it is sampled at the callback's time | callbacks after the render; a second instant |
| `an_opportunity_calls_each_callback_once` | **acceptance (c)**: one turn, and a second update at the same instant, call each once | a run for every update |
| `a_listeners_request_runs_in_the_same_opportunity` | a request made in an animation listener is called in that turn | a copy taken before the events |
| `no_task_runs_between_callback_and_paint` | a callback draws on a canvas, sets a class and posts a message; the handler removes the class and sets an input's value. First picture: the class, the old value. The handler runs in the next turn, and the second picture has no class and the new value. The document has no observer | the drain in `sync_dirty_canvases`; an intake after the layout observations |
| `a_callback_that_only_changes_a_form_control_is_painted` | the picture of the same turn has the value; no observer in the document | a callback outside the baseline |
| `the_callbacks_time_is_not_ahead_of_the_clock` | wall clock: a timer and a callback in one turn; the callback's argument is not less than the timer's `performance.now()` and not greater than its own | a time taken before the tasks; a second origin |
| `a_loop_that_changes_nothing_keeps_the_pace` | after an opportunity `idle_wait_timeout` is `FRAME_INTERVAL`, `RENDER_PASSES` 0, a turn 5 ms later calls nothing | a clock moved only by a render |
| `a_page_without_callbacks_sleeps` | `idle_wait_timeout` = `DEFAULT_POLL_INTERVAL` before a request, after the run, after a cancel; no bracket opened | no emptiness test |
| `hidden_documents_keep_their_callbacks` | hidden: no call, poll interval; a cancel while hidden removes the wish; shown: one call of what is left | the term before the visibility check |
| `parents_events_and_callbacks_precede_the_frames` | trace: parent event, frame event, parent callback, frame callback | one loop in place of two |
| `a_callback_requested_before_a_navigation_never_runs` | a timer requests a frame and calls `location.assign` 5 ms after an opportunity: no call, and the new document's map is empty | an opportunity for the sake of the navigation; no clear at release |
| `navigation_in_a_callback_lets_the_rest_run` | a later callback of the same opportunity runs; what it requests does not run in the next document | a run that stops at a staged navigation |
| `t1_held_context_draws_in_an_animation_frame_callback` in `content/event_loop/tests/held_objects.rs` | #1400's T1 with a callback in place of the timer: a held 2D context draws and the picture has it | a bracket that ends before the callback's drawing is synced |

Frame on another thread, B:

| Test | Shows | Red if |
|---|---|---|
| `a_pending_callback_asks_for_a_frame` | `WantsAnimationFrame(true)`, `RequestFrame`; after the last run `WantsAnimationFrame(false)` | the term of §1.2 |
| `an_admitted_frame_runs_callbacks_between_events_and_picture` | events, then callbacks, then the picture with the callback's change, one time for all | the call after the update |
| `a_refused_frame_keeps_its_callbacks` | a refusal: no call; a request made after it is still in the map and runs at the next admission | a run on any answer; a map cleared by a refusal |
| `an_instant_that_the_timeline_refuses_runs_no_callback` | a second admission at the same instant: no call, the map is kept | a run without a sample |

These tests are the guard for the supported surface; matching web platform tests are the exit gate's work.

## §5. Files, size, start conditions

**PR A** (shell only):

| File | Change | Body lines, estimate |
|---|---|---|
| `crates/shell/elidex-shell/src/content/frame_clock.rs` (NEW) | `FrameClock`, `now`, `frame_wanted`, `take_frame_opportunity` | 90 |
| `crates/shell/elidex-shell/src/animation/frame.rs` | the answer of `advance_animation_frame` | 15 |
| `crates/shell/elidex-shell/src/content/event_loop.rs`, `crates/shell/elidex-shell/src/content/mod.rs` | the clock's field, the wait, the head of `update_documents` **[planned]**, `collect_for_others` and its second call | 50 |
| `crates/shell/elidex-shell/src/content/iframe/render.rs` | the selection, pass 1 and its result | 30 |
| `crates/shell/elidex-shell/src/content/iframe/thread.rs` | `FrameThread::turn`, the admitted block, when it asks, when it paints on its own | 80 |
| `crates/shell/elidex-shell/src/content/iframe/mod.rs`, `types.rs`, `messages.rs` | the rule for a request, two fields, the bounded drain, the disconnect, `has_mail` | 55 |
| `crates/shell/elidex-shell/src/pipeline/document_end.rs` | the focus field | 10 |

About 330 lines without tests, about 800 of tests, and the clock argument of every caller (counted in §4).

**PR B**:

| File | Change | Body lines, estimate |
|---|---|---|
| `vm/animation_frame.rs` (NEW) | the two maps, two natives, the run | 140 |
| `mod.rs`, `init.rs` (field), `gc/roots.rs`, `gc/collect.rs` (roots), `lifecycle.rs` (clear, taxonomy line), `host/window.rs` (two table rows), `host/pending_tasks.rs` (`run_in_task_turn`, used by the run, by `deliver_arrivals` and by the end of a bracket), all under `crates/script/elidex-js/src/vm/` | as named | 60 |
| `crates/script/elidex-script-session/src/engine.rs`, `crates/script/elidex-js/src/engine.rs` | three `HostDriver` methods; `drain_reactions` without the intake | 45 |
| `crates/shell/elidex-shell/src/animation/frame.rs`, `crates/shell/elidex-shell/src/lib.rs` | the term, the bracket method; `sync_dirty_canvases`, `run_queued_tasks` | 35 |
| `crates/shell/elidex-shell/src/content/iframe/render.rs`, `thread.rs` | pass 2; one call | 15 |

About 295 lines without tests and about 650 of tests. With B also the status text on these operations in `docs/design/{en,ja}` chapters 5, 9, 13, 14 and 17, the roadmap rows of `M4-13:#raf-tick`, and the ledger row.

**Lengths**, measured on main and on the 3b branch: `content/mod.rs` 947 / 962, `content/event_loop.rs` 876 / 889, `lib.rs` 903 / 914, `crates/script/elidex-js/src/engine.rs` 939, `vm/init.rs` 940. PR 3 changes the first three again. They are measured again at the start of each PR, and a file that the PR would take past 1000 is split first, alone; the clock has its own file for that reason. `vm/mod.rs` and `gc/collect.rs` are over 1000 lines; B adds one field and one line to a list of roots, and neither place has a seam that this work would cut along. `HostDriver` has one implementation (verified 2026-12-29 via `git grep 'HostDriver for'`), so the methods get no default body; `ScriptEngine` has three, which is why the start of a task turn is a method of `HostDriver`.

**Read again at the start**, on main after 3b and PR 3 (for B: after A too). Each **[planned]** statement has its check:

- R1 (A) `update_documents` exists, is the only caller of `ContentState::re_render`, and is called in every step 5, behind the turns of the page and of its frames. If a caller of `re_render` is left, it gets the head too, or the plan stops
- R2 (A) every caller of `update_documents` raises its document's flag first, so that `frame_wanted` holds for it; and each caller outside step 5 is followed by step 5 of the same turn, so that phase 4 collects for it
- R3 readers and writers of the frame time in work of other lanes:
  - R3a (A) `render_owed` (3b): a term of the wait and of the render question at the branch head. Check whether PR 3 folded it into the update flag; if not, it is a term of `frame_wanted`. The prompt's paint (`ContentState::ask_user`) is a style pass and a list outside an update and runs no script; it takes no time, like a paint between opportunities. Check that it still calls neither `re_render` nor `update_documents`
  - R3b (A) `#11-input-renders-once-per-message` (CI/tools, design only): it takes the time of the previous opportunity as an input. It reads `FrameClock` and adds no second instant for opportunities; its own limit "painted at the latest 16 ms after a paint was first wanted" needs its own instant. It also owns the paint before a navigation
  - R3c display list PR 3: (1, A) `needs_update` exists per document, also on a frame thread's pipeline, and `idle_wait_timeout` waits for the rest of the interval while one holds; (2, A) where an update of the page or of a frame writes the frame time: these writes go; (3, B) script in an update runs between `before_script` and its comparison, and the answer goes into the document's flag before the update asks it; (4, A) the order of step 5: the block of today stands before the frames' turns; (5, A) the last sentence of its §6.2 "The wait" was corrected by CI/tools (PM 4238)
  - R3d (A) display list PR 4 is not on main: a frame thread's list is still dropped by `drain_frames`, and its loop still renders at its own interval
- R4 (A) every use of `last_frame`, `idle_wait_timeout` and the readers of §1.2
- R5 (A) `iframe_thread_main`: 3b changes its messages (`FrameAnswer`); visibility slice 2 (L1) changes both loops. Tell L1 before the code, with the changed answer in a hidden tab
- R6 (B) the prompt is still a wait that runs no task and handles no message, and no dialog a callback can open pumps a turn. If one does, test (c) gets that case
- R7 (B) `release_document_state`, `sync_dirty_canvases` and its comment, `enter_task_turn`, `begin_task_turn`, `drain_tasks`, `deliver_arrivals` and `TaskTurn::defers`: PR-0b (CI/tools, in work) edits the task turn in the same file. Also: which sources still cannot wait; every caller of `settle_tasks_and_reactions` and of `drain_reactions`, and that no script is evaluated inside an update (its end would take in); the tests of `elidex-js` and `elidex-shell` that expect a waiting message at a bracket's end, whose expectation moves to the next start of a task turn
- R8 (A) the wake: if PR-5 of the webcrypto umbrella has landed, the mailbox, the requests and the wishes of a frame's thread use it, the mailbox term of the wait goes, and `FRAME_ANSWER_LIMIT` loses the poll interval

## §6. Deferred, with receivers

| Slot | What stays | Trigger | Re-evaluate |
|---|---|---|---|
| `#11-worker-animation-frame-callbacks` (registered by the PM at B's landing; Owner VM P4) | a frame grant from the owner to the worker (§1.9) | a worker can hold an `OffscreenCanvas` that is shown, or the worker channel gets visibility | 2027-02-28 |
| `#11-high-resolution-time-not-coarsened` (registered; VM P4) | no clock that a page reads is coarsened, the callback's argument included | exists today | 2027-03-31 |
| `#11-resize-observer-no-loop-back` (registered; Layout) | the loop of step 16 before the paint of the same update | the landing of display list PR 3 | 2027-02-28 |
| `#11-document-scroll-event-not-fired` (registered; L3) | `scroll` in step 9, before the animation events of the same update | the landing of A, which gives the step its place | 2027-02-28 |
| `#11-webidl-global-interface-members-own` (L3) | the two operations as own properties of the window, with all others | exists | 2027-03-31 |
| `#11-vm-host-receiver-brand-check-unification` | the receiver check of the two operations, with all others | exists | its own date |
| `#11-input-renders-once-per-message` (CI/tools) | the paint between opportunities, the one before a navigation included; with it the remainder of §1.3 and the media change events outside an opportunity (§3, step 10) | exists; PM 4238 appended the bound | its own date |
| `#11-cross-document-rendering-order` (Layout) | one order over all documents, frames on their own threads included | exists | 2027-01-15 |
| `#11-webcrypto-ops-not-in-parallel`, PR-5 | the wake of the parent's loop by a frame's thread (R8) | exists | its own date |
| `#11-oop-iframe-parent-rerender-on-child-frame` (display list PR 4) | a frame thread's picture in the tab | exists | its own date |
| `#11-app-mode-second-navigation-driver` (L3) | the host without a content thread takes no opportunity (§8 O3) | exists | 2027-02-28 |

The first four rows have their texts in the PM's record (PM 4265, PM 4266), with owner and date as proposed there; this memo states no slot text.

`M4-13:#raf-tick` stays open after B, for `requestIdleCallback` alone. Its text loses the two operations that are done and gets §1.10 as its pointer, re-evaluation 2027-02-28 as now.

After B's landing two plans each repeat one check with a public callback: the visibility umbrella (L1, `docs/plans/2026-12-nested-document-visibility-umbrella.md`) and the animation umbrella (`docs/plans/2026-12-animation-sampled-value-dependencies.md`). The landing report names both; the receiver of each check is that plan's owner (§8 O6).

## §7. Authority

The specification decides both operations, the run with its order, the one time and the order of steps (rows of §3). It leaves open the rate and when an opportunity occurs (step 5 and the note on rendering opportunities), the wrap of the handle and where the map lives: these follow from the principles (one clock; VM-defined; lifetime class 2) and from the rulings PM 4238, PM 4239, PM 4265 and PM 4266. No behaviour here is taken from another engine.

## §8. Open points

**O1. Where the update stands in the turn.** Settled: tasks, events, callbacks, render (the specification's one task).

**O2. The pace.** Settled by PM 4238 and PM 4239: §1.3 and §1.4.

**O3. The host without a content thread** (`App::pump_inline_tasks`). It takes no opportunity at all, for CSS animations either, and only tests use it **[read]**. A callback requested there never runs. B leaves it and says so in its doc comment; the receiver is `#11-app-mode-second-navigation-driver`, which decides that host's end.

**O4. The reach of "before a navigation".** Settled, narrower still (PM 4265, PM 4266): no opportunity for the sake of any navigation, of script, of the user or of a frame (§1.4).

**O5. Slots for the differences found while filling §3.** Settled (PM 4265, PM 4266): the PM registered `#11-high-resolution-time-not-coarsened`, `#11-resize-observer-no-loop-back` and `#11-document-scroll-event-not-fired`, and registers `#11-worker-animation-frame-callbacks` at B's landing.

**O6. The two checks after the landing** (§6, last paragraph) have no slot. Recommendation: the PM appends one line to each plan's row.

**O7. What a frame's document asks of others is never collected** (§0, last row). It exists today and neither PR changes it; A's guarantee is for the tab's document. Receiver: `#11-browsing-context-model-window-open-postmessage`, whose part on iframe-originated requests is the note (T3).

**O8. A message that a listener posts to its own window runs at the end of that listener's dispatch.** A dispatch is no task turn, so the message is not deferred **[read]** `TaskTurn::defers`; this holds for every event today, and from A on for an animation listener inside the update. B's rule covers what a task turn deferred, not this. Recommendation: the PM appends it to `#11-vm-task-turn-remaining-sources`, whose work is which tasks may wait.

**O9. A frame on its own thread that paints without an answer starts a transition at a stale time** (§1.5, remainder). It needs a parent that does not answer for 116 ms; on main every render of such a frame has it. Recommendation: the PM appends it to `#11-oop-iframe-parent-rerender-on-child-frame`, because display list PR 4 rewrites when that loop renders.
