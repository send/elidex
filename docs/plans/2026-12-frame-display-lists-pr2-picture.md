# A frame's display list by reference (PR 2 of the frame display lists)

- **Program**: `docs/plans/2026-12-frame-display-lists.md` (umbrella), row 2 of its §8. Its decisions hold: the item (§4), the message and the table (§5.1), the lifetime (§5.3), the drawing side (§5.4). This plan says where each piece goes in the code of today, what the umbrella left open, and how each promise is tested.
- **Base**: `origin/main` at `905d17e7e`. Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Everything was read, nothing was run.
- **Before it**: PRs 0, 1 and O, the opacity groups and one turn for every document are on main. **After it**: PR 3.
- **Not here**: which document updates and when (PR 3), painting a frame that has its own thread (PR 4). A page still renders when a frame in its thread does.

## §1. What changes

| Where | Today | After |
|---|---|---|
| `crates/core/elidex-render/src/display_list.rs` | `SubDisplayList { offset, clip, list }`; the component `IframeDisplayList` | `Frame { navigable, offset, clip }` (NEW); the component is deleted |
| `crates/core/elidex-render/src/picture.rs` (NEW) | – | `Picture`, `PictureUpdate`, `FrameChange { Shows, Ended }`, `Picture::apply` (all NEW) |
| `crates/core/elidex-render/src/builder/walk.rs` | emits the item if the element has the component | emits it for an `<iframe>` with one box and a connection (`EcsDom::iframe_navigable`); children are not painted, as today |
| `crates/core/elidex-render/src/vello_backend.rs` | draws the list in the item | takes a `Picture`; looks the list up; no entry: no layer, nothing drawn; stops at `MAX_IFRAME_DEPTH` |
| `lib.rs`, `pipeline.rs` | `PipelineResult::display_list: DisplayList` | `Arc<DisplayList>`; a build makes a new one, `handle_wheel` and the clamp of `re_render` patch through `Arc::make_mut` |
| `content/iframe/mod.rs` | `remove`, `take_all` | both record `Ended`; the registry holds the changes not sent yet (§2.1) |
| `content/iframe/lifecycle.rs` | `register_iframe_entry` writes the component; `clear_shown_frame` removes it | records `Shows`; `clear_shown_frame` keeps only its focus half and is named for it |
| `content/iframe/render.rs` | `re_render_all_iframes` writes the component and a cache | records `Shows`; `set_iframe_display_list` and `cached_display_list` go |
| `content/mod.rs` | `send_display_list`, 26 calls outside tests; a second build of the page's list at the end of `re_render` | `send_picture` (NEW) (§2.2); the second build goes (§2.3) |
| `ipc.rs`, `content/iframe/types.rs` | two `DisplayListReady` | two `Picture(PictureUpdate)`; `IframeToBrowser::WantsAnimationFrame(bool)` (NEW) |
| `content/iframe/thread.rs` | every list carries the wish for an animation frame | the list alone, every 16 ms as today; the wish when it changed (§2.4) |
| `app/tab.rs`, `app/content_messages.rs`, `app/render.rs`, `app/inline.rs`, `app/threaded.rs` | the tab holds a `DisplayList` | it holds a `Picture`; inline mode makes one with an empty table |

26 calls: verified 2026-12-27 via `git grep -c 'send_display_list()' -- crates` (27 hits, one of them in `content_history_phase_sep_tests.rs`).

## §2. What the umbrella left open

### §2.1 Who holds the changes that were not sent

**The registry holds them**: `IframeRegistry::changes: Vec<(NavigableId, FrameChange)>` (NEW), private, filled only by its own methods and emptied by `take_changes` (NEW), which `send_picture` calls. The umbrella put one outbox on `ContentState`; but the promise is that no exit can forget `Ended`, and the two exits are methods of the registry that see no `ContentState`. With the vector next to `entries`, an entry cannot leave without its record. `ContentState::sent_list: Option<Arc<DisplayList>>` (NEW) is the other half, the page's list sent last. One registry lives as long as its content thread (it is made once, in `ContentState`), so no change is lost at a navigation. Rank: design principle (Security by structure: the invariant is closed by the type's privacy).

`Shows` is recorded by `IframeRegistry::show(entity, list)` (NEW), which reads the id from the entry. An entry whose `navigable` is `None` exists only between its making and its registration; `show` and the exits record nothing for it. `activate` inserts into the map. Both callers of `insert` take the old entry out first, so nothing is written over today; if something is, `activate` records `Ended` for the entry that the map gives back. So every way out of the map records.

**Order in the vector** is the order of the events, so a frame that navigated gives `Ended`, `Shows` for one id. Two `Shows` for one id in one turn are both kept: `apply` keeps the last, and removing the first would cost a search for no gain in what is drawn.

### §2.2 `send_picture`

It builds `PictureUpdate { page, frames }`: `page` is the list if it is not the `Arc` of `sent_list`; `frames` is `take_changes`. If both are empty it sends nothing and wakes nobody.

- **Tests that count messages.** `count_display_lists` in `content_test_support.rs` reads "a send happened" from the number of messages. A send with no new list was one message and is now none. Where a test expects **no** message to prove that a guard held, the guard's absence could now also give none. The one found by reading is `content_history_pump_turn_tests.rs` (a drain after teardown must not send). Such a test keeps its power only if the dead pipeline has a list that was not sent, so it gets one. The opposite also exists: a test that waits for a message that no longer comes, because nothing in it is new. The implementation goes through every caller of the counter and every receive loop, and lists for each which of the three it is.
- **After the tab's end is closed**, the send is ignored, as today.

### §2.3 The second build at the end of `ContentState::re_render`

It exists because a frame that the rescan or the lazy check registered was not in the list built before. The item no longer depends on the registry, so the build goes. It also painted one more thing: what the page's `load` listener changed, when the listener ran inside the rescan. That happens only for `FrameLoadEvent::Now`: an `<iframe>` that keeps its initial `about:blank` (no `src`, no `srcdoc`, or a blank `src`). Every other frame reports a finished document, and `fire_finished_frame_loads` of the next turn compares and paints.

The version alone does not tell that such a listener changed something: `input.value = 'x'` and `focus()` move no version. So:

- `register_iframe_entry` takes `TurnRender::before_script` before it dispatches the event for `Now`, and asks `needs_render` after it. If the answer is yes it sets `ContentState::render_owed` (NEW).
- Step 5 of the turn renders the page if the mark is set. `re_render` clears it **before it does anything else**, so a mark that is set during the render stays.
- `idle_wait_timeout` treats the mark like a wanted animation frame, inside its branch for a visible page: at most the rest of the frame interval. A wait of zero would let a listener that always adds such a frame run without a pause (umbrella §6.2).

So this change of the page is painted up to 16 ms later than today. What observer callbacks change is not in the mark: it was not in the second build's reason either, and it waits for the next turn as today. PR 3 replaces the mark's readers with its own question.

**One mark for two plans.** `docs/plans/2026-12-beforeunload-prompt.md` §5.4 has `ContentState::render_owed` with the same meaning. The PR that lands first makes the field, the second uses it.

### §2.4 The wish for an animation frame

The thread keeps the value it told last, `true` at the start like the page's side (`OutOfProcessIframe::needs_animation_frame`), and sends `WantsAnimationFrame` after a turn in which `PipelineResult::needs_animation_frame` differs. A thread that replaced its document tells the difference in the same way. `drain_frames` stores it. A closed channel sets it to false, after every message that arrived before the close was handled: today `try_recv` treats "closed" as "empty", so a thread that is gone keeps the page at the rate of the frame interval. PR 4 has the row about a thread that is gone; the flag's part is here, because the flag gets its own message here.

`IframeToBrowser::Picture` of a thread is received and dropped: nothing reads `OutOfProcessIframe::display_list` today, and the field goes. The box of such a frame stays empty until PR 4, as today: the page's list has the reference and the table has no entry.

### §2.5 The table on the drawing side

`Picture { page: Arc<DisplayList>, frames: HashMap<NavigableId, Arc<DisplayList>> }`, both fields private, with `page()`, `frame(&NavigableId)` and `apply`. An `Ended` for an unknown id is allowed (a frame that ended before its first list was sent). Culling: the viewport rectangle goes into the frame's list as it does today.

A `DisplayList` that is held twice is copied by `Arc::make_mut` at a wheel scroll. Today every send copies the whole list, so a scroll copies it once in both.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §7.3.1 Navigables | id | a new unique internal value | `EcsDom::iframe_navigable`, `DisplayItem::Frame` | ✓ | no |
| WHATWG HTML §7.3.1 Navigables | active document | the frame shows the list of its active document | `IframeRegistry::show`, `remove`, `take_all` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 22 | the user interface reflects the current state of each document | `send_picture`, `Picture::apply` | ✓ for frames in the page's thread; a frame thread is PR 4 | yes |
| WHATWG HTML §15.4.1 Embedded content | an `iframe` is a replaced element | its children are not painted | `builder/walk.rs` | ✓ | no |

**Breadth**: K=1, M=4. One PR.

### §3.1 User-input touch audit

Script chooses how many frames there are and how often they change: one entry for each registered frame, and the changes of one turn are bounded by what the turn did. The table cannot grow beyond the registry: every id in it came from an entry, and every exit records its end.

## §4. Coupled invariants

- **P1** the page's list never holds a frame's list. **P2** an entry of the table exists only while the registry has the entry. **P3** one message is one state. **P4** nothing new, no message. **P5** what is drawn is what was drawn before.
- P1 × P5: the first list of a new frame is in the message that has its reference (R14). P2 × P3: `Ended` and the page's list without the reference are in one message (R4). P2 × P4: an `Ended` alone is something new and is sent (T1). P3 × P4: a page list alone leaves the frames as they are (R9). P1 × P4: a frame that changed without the page does not send the page's list again; until PR 3 the page renders in that turn, so its list is new and is sent. P2 × P5: a frame that navigates and gets no document keeps its list (R15).

## §5. Tests

R1 to R17 of the umbrella's §9, with these additions:

| | Act | Expected | Mutant |
|---|---|---|---|
| T1 | an entry leaves while the page's list is the one sent last | one message, `page` empty, one `Ended` | the send looks at the page's list only |
| T2 | script adds an `<iframe>` with no `src` and no `srcdoc`; the page's `load` listener for it changes a colour | the wait is at most the rest of the frame interval, and the next message has the new colour | the mark is not set; the wait does not look at the mark |
| T2b | T2 with a listener that only sets the `value` of an `<input>` of the page | the next message has the new text | the mark is set from the version alone |
| T2c | T2 with a listener that changes nothing the page shows | no further render | the mark is set without a comparison |
| T2d | T2 in a hidden page | the wait is the poll interval | the condition stands outside the branch for a visible page |
| T3 | a frame thread is gone; the page is idle | the page waits for the poll interval | "closed" is read as "empty" |
| T4 | every test that expects no message (§2.2) | red with its guard taken out | – |

R1 compares two scenes. The old nested form is gone from the code, so the expected scene is built by hand in the test: the page's items, then a layer with the clip and the transform, then the frame's items.

## §6. Size, order of work, timing

About 420 lines of code and 450 of tests; `content_tests.rs` is at 990 lines and `content/mod.rs` at 910, so new cells go into a new file `content/picture_tests.rs` (NEW), and the message rename must not add lines to the first.

Commits, each of which builds: (1) `PipelineResult::display_list` as an `Arc`; (2) `WantsAnimationFrame`; (3) the item, the table, the registry's record and the send, which cannot be split (umbrella §8).

**Timing** (umbrella §9, row PR 2): one page render with its send and one scene build, for a page of 2,000 blocks with 0, 1 and 5 frames of 2,000 blocks; limit 1.05 against main. The base is the merge base of the PR.

## §7. What stays open

- The page renders when only a frame changed: PR 3. A frame in its own thread is not painted: PR 4. Every frame is laid out for 1024 x 768: `#11-iframe-build-viewport`.
- `unload 3b` (L3; `docs/plans/2026-12-beforeunload-prompt.md`) splits `ContentState::re_render` into `settle_before_paint` and `paint`, moves the clamp and `update_scroll_offset` into `paint`, and sends the list from `ask_user`. Here that send is `send_picture`; during the rescan it carries the recorded changes and the page's list in one message. The order of the two PRs is free, the later one merges the other, and the mark of §2.3 is shared.
- The umbrella's lines that name the outbox (§0 to §7) are changed to the registry's record in this PR.
