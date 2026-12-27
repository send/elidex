# A frame's display list by reference (PR 2 of the frame display lists)

- **Program**: `docs/plans/2026-12-frame-display-lists.md` (umbrella), row 2 of its §8. Its decisions hold: the item (§4), the message and the table (§5.1), the lifetime (§5.3), the drawing side (§5.4). This plan says where each piece goes in the code of today, what the umbrella left open, and how each promise is tested.
- **Base**: `origin/main` at `4200f02c2`. Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Everything was read, nothing was run.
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
| `content/mod.rs` | `send_display_list`, 26 calls outside tests | `send_picture` (NEW) (§2.2); the second build at the end of `re_render` stays (§2.3) |
| `ipc.rs`, `content/iframe/types.rs` | two `DisplayListReady` | two `Picture(PictureUpdate)`; `IframeToBrowser::WantsAnimationFrame(bool)` (NEW) |
| `content/iframe/thread.rs` | every list carries the wish for an animation frame | the list alone, every 16 ms as today; the wish when it changed (§2.4) |
| `app/tab.rs`, `app/content_messages.rs`, `app/render.rs`, `app/inline.rs`, `app/threaded.rs` | the tab holds a `DisplayList` | it holds a `Picture`; inline mode makes one with an empty table |
| `lib.rs`, `build_pipeline` | returns `DisplayList` | returns the `Arc` |

26 calls: verified 2026-12-27 via `git grep -c 'send_display_list()' -- crates` (27 hits, one of them in `content_history_phase_sep_tests.rs`).

## §2. What the umbrella left open

### §2.1 Who holds the changes that were not sent

**The registry holds them**: `IframeRegistry::changes: Vec<(NavigableId, FrameChange)>` (NEW), private, filled only by its own methods and emptied by `take_changes` (NEW), which `send_picture` calls. The umbrella put one outbox on `ContentState`; but the promise is that no exit can forget `Ended`, and the two exits are methods of the registry that see no `ContentState`. With the vector next to `entries`, an entry cannot leave without its record. `ContentState::sent_list: Arc<DisplayList>` (NEW, empty at first) is the other half, the page's list sent last. One registry lives as long as its content thread (it is made once, in `ContentState`), so no change is lost at a navigation. Rank: design principle (Security by structure: the invariant is closed by the type's privacy).

`Shows` is recorded by `IframeRegistry::show(entity, list)` (NEW), which reads the id from the entry. An entry whose `navigable` is `None` exists only between its making and its registration; `show` and the exits record nothing for it. `activate` inserts into the map. Both callers of `insert` take the old entry out first, so nothing is written over today. `activate` takes an old entry out through `remove`, which records `Ended`, before it inserts. So every way out of the map records.

**Order in the vector** is the order of the events, so a frame that navigated gives `Ended`, `Shows` for one id. Two `Shows` for one id in one turn are both kept: `apply` keeps the last, and removing the first would cost a search for no gain in what is drawn.

### §2.2 `send_picture`

It builds `PictureUpdate { page, frames }`: `page` is the list if it is not the `Arc` of `sent_list`; `frames` is `take_changes`. If both are empty it sends nothing and wakes nobody.

- **A document that was destroyed sends nothing.** `send_picture` asks `PipelineResult::is_destroyed` first. Today some callers ask and some do not: after a `Shutdown` that arrives while a form submission waits for a service worker, `handle_click` goes on to an unguarded send. With this PR that send would carry the `Ended` of every frame, and the last picture of the tab would lose them (R7). Two callers have a guard, both in `content/drain_host.rs`. `ship_frame`'s protected only the send and goes; its test keeps its power, as its fixture never sent, and its mutant is now in `send_picture`. `route_window_opens`' stays: it also protects the queue and a render, and the second assertion of its test (the open is still queued) is the one that turns red without it. The comments that list `ship_frame` as a seam that fails closed at entry (`drain_host.rs`, step 0 in `event_loop.rs`, the test's doc) are changed.
- **Tests that count messages.** `count_display_lists` in `content_test_support.rs` reads "a send happened" from the number of messages. A send with nothing new was a message and is none now. So **a zero or an exact number excludes a redundant send only if the page's list was not sent before the measured step**. Where it was, the test asserts on a new test-only counter of the calls of `send_picture` that passed the guard. By reading, these need it: `content_history_phase_sep_tests.rs` lines 239 and 375; `content_history_drain_tests.rs` lines 87 and 200; `content/event_loop/tests/child_positions.rs` lines 165 and 380; `content/event_loop/tests/typed.rs` line 211; `content/event_loop.rs` line 663. The cells that expect one message after one render, there and in `content_key_target_tests.rs` and `iframe_load_event_tests.rs`, get it too. The other direction exists too: a receive loop that waits for a message that no longer comes. The implementation goes through every caller of the counter and every receive loop and lists for each which of these it is.
- **After the tab's end is closed**, the send is ignored, as today.

### §2.3 The second build at the end of `ContentState::re_render` stays until PR 3

It runs when the rescan or the lazy check changed the frames. The umbrella planned to delete it here, because the item no longer depends on the registry. But it does a second job: it paints what script changed after the first build, that is the layout observers' callbacks and the page's `load` listener for a frame that keeps its initial blank document. Without it,

- a frame that a callback removed would send `Ended` with a page list that still has the element's box, for up to the poll interval of 100 ms, and
- a callback that sets only the `value` of an `<input>`, in an update whose rescan only retired a frame, would not be painted until something else renders: no version moves, no frame is owed a render, and callbacks have no baseline.

"Who asks for the next update" is PR 3's question. Its `update_due` rule 1 (umbrella §6.2) covers script in observers' callbacks and in the rescan, so PR 3 deletes the build and joins `render_owed` of `docs/plans/2026-12-beforeunload-prompt.md` §5.4. Until then the build runs as today, and its comment says what it is for. It makes a new `Arc`; the one send after it carries that list only. What PR 3 must keep is that such a change is always painted. Which message carries it changes there to the next update's (umbrella §6.2, "The wait"), and PR 3 rewrites the expected results of T2 and T2c to say so.

### §2.4 The wish for an animation frame

The thread keeps the value it told last, `true` at the start like the page's side (`OutOfProcessIframe::needs_animation_frame`), and compares it with `PipelineResult::needs_animation_frame` at the end of each pass of its loop, after the render (style can start an animation). If they differ it sends `WantsAnimationFrame`. A thread that replaced its document tells the difference in the same way. `drain_frames` stores it. A closed channel sets it to false, after every message that arrived before the close was handled: today `try_recv` treats "closed" as "empty", so a thread that is gone keeps the page at the rate of the frame interval. PR 4 has the row about a thread that is gone; the flag's part is here, because the flag gets its own message here.

`IframeToBrowser::Picture` of a thread is received and dropped: nothing reads `OutOfProcessIframe::display_list` today, and the field goes. The box of such a frame stays empty until PR 4, as today: the page's list has the reference and the table has no entry.

### §2.5 The table on the drawing side

**Why not a component.** `IframeDisplayList` was one, on the `<iframe>` element. The rule of side stores asks for a component where a value is a fact of an entity. A frame's list is not a fact of the page's element: it is output of the frame's own document, whose pipeline keeps it. The reader is the browser thread, which has no World, and the key is a navigable. `IframeRegistry::changes` is a queue of messages (umbrella §2, §5.1).

`Picture { page: Arc<DisplayList>, frames: HashMap<NavigableId, Arc<DisplayList>> }`, both fields private, with `page()`, `frame(&NavigableId)` and `apply`. An `Ended` for an unknown id is allowed (a frame that ended before its first list was sent). The depth limit stops a cycle of references; it does not bound the work of a table with many references to one id, which cannot arise, as each id is one connection. Culling: the viewport rectangle goes into the frame's list as it does today.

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

Script chooses how many frames there are and how often they change: one entry for each registered frame, and the changes of one turn are bounded by what the turn did. The table cannot grow beyond the registry: every id in it came from an entry, and every exit records its end. The ends of a destroyed document are not sent, and its tab gets no more messages.

## §4. Coupled invariants

- **P1** the page's list never holds a frame's list. **P2** while the page's document is not destroyed, an entry of the table exists only while the registry has the entry. **P3** one message is one state. **P4** nothing new, no message. **P5** what is drawn is what was drawn before.
- P1 × P5: the first list of a new frame is in the message that has its reference (R14). P2 × P3: `Ended` and the page's list without the reference are in one message (R4). P2 × P4: an `Ended` alone is something new and is sent (T1). P3 × P4: a page list alone leaves the frames as they are (R9). P1 × P4: a frame that changed without the page does not send the page's list again; until PR 3 the page renders in that turn, so its list is new and is sent. P2 × P5: a frame that navigates and gets no document keeps its list (R15); a destroyed document sends no `Ended`, so the last picture stays whole (R7, T2b).

## §5. Tests

R1 to R17 of the umbrella's §9, with these additions:

| | Act | Expected | Mutant |
|---|---|---|---|
| T1 | (on the registry and `send_picture`; no turn of today reaches it) an entry leaves while the page's list is the one sent last | one message, `page` empty, one `Ended` | the send looks at the page's list only |
| T2 | script adds an `<iframe>` with no `src` and no `srcdoc`; the page's `load` listener for it sets the `value` of an `<input>` | the message of the same turn shows the new text, as today | the second build is taken out |
| T2b | two frames shown and sent; `Shutdown` while a caller is still in its handler, which then sends | no message | `send_picture` does not ask |
| T2c | one update: script removes an `<iframe>`, and a `ResizeObserver` callback sets the `value` of an `<input>` | the same message has `Ended` and a page list with the new text | the second build is taken out |
| T3 | a frame thread is gone; the page is idle | the page waits for the poll interval | "closed" is read as "empty" |
| T4 | every test that expects no message or an exact number (§2.2) | red with its guard taken out | – |

R12 uses a list with one reference to its own id. R1 compares two scenes. The old nested form is gone from the code, so the expected scene is built by hand in the test: the page's items, then a layer with the clip and the transform, then the frame's items.

## §6. Size, order of work, timing

About 420 lines of code and 450 of tests; `content_tests.rs` is at 990 lines and `content/mod.rs` at 910, so new cells go into a new file `content/picture_tests.rs` (NEW), and the message rename must not add lines to the first.

Commits, each of which builds: (1) `PipelineResult::display_list` as an `Arc`; (2) `WantsAnimationFrame`; (3) the item, the table, the registry's record and the send, which cannot be split (umbrella §8).

**Timing** (umbrella §9, row PR 2): one page render with its send and one scene build, for a page of 2,000 blocks with 0, 1 and 5 frames of 2,000 blocks; limit 1.05 against main. The base is the merge base of the PR.

## §7. What stays open

- The page renders when only a frame changed: PR 3. A frame in its own thread is not painted: PR 4. Every frame is laid out for 1024 x 768: `#11-iframe-build-viewport`.
- `unload 3b` (L3; `docs/plans/2026-12-beforeunload-prompt.md`) splits `ContentState::re_render` into `settle_before_paint` and `paint`, moves the clamp and `update_scroll_offset` into `paint`, and sends the list from `ask_user`. Here that send is `send_picture`; during the rescan it carries the recorded changes and the page's list in one message. The order of the two PRs is free; the later one merges the other. This PR has no mark: `render_owed` is that plan's.
- The umbrella's lines that name the outbox (§0 to §7) are changed to the registry's record in this PR.
