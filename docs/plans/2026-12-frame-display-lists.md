# A page's display list refers to its frames' lists (umbrella)

- **What**: the page's display list no longer holds a frame's list. It holds a reference, and the side that draws looks the frame's list up. A frame can then be painted again without the page, and a frame in its own thread is painted at all.
- **Slot**: `#11-parent-display-list-holds-child-lists`. PR 4 also closes `#11-oop-iframe-parent-rerender-on-child-frame`. PR 5 closes `#11-frame-intersection-observer-implicit-root` and `#11-intersection-observer-cross-origin-rootbounds`.
- **Base for every code cite**: `origin/main` at `5859c86b2`. Paths are under `crates/shell/elidex-shell/src/` unless they start with `crates/`. Plan only. Everything here was read, not run. The numbers in §9 come from #1371.
- **Shape**: an umbrella with seven PRs (§8). Each PR gets its own plan and its own plan review before code.
- **Not here**: nested frames (`#11-nested-iframe-loading`), the size a frame's document is laid out for (`#11-iframe-build-viewport`), a frame where only time moved (`#11-animation-time-only-frame-gate`).

## §0. What is decided

1. **The reference is the frame's navigable.** `DisplayItem::Frame { navigable, offset, clip }` (NEW) replaces `SubDisplayList`. The key is `NavigableId`, kept as a component fact on the `<iframe>` (§4).
2. **One message is one picture.** `PictureUpdate` (NEW) carries the page's list if it was built again, and for each frame that changed its new list or its end. The drawing side applies a message as a whole (§5).
3. **One path for both kinds of frame.** A frame in the page's thread and a frame in its own thread record their list in the same place, the page's frame registry. No list is written into the page's DOM (§5).
4. **Each document decides about its own rendering update.** A turn in which only a frame changed updates only that frame. Documents update in container order, the page first (§6). One function says whether a document changed since its last list, for the page and for a frame (§6.2).
5. **A document's update always builds that document's list.** The program removes updates. It never removes the list from an update, so image pixels need no new comparison (§7.2).
6. **`RenderInputs` and `Inputs` stay two questions**, asked for each document. What changed since the last list is read from the document itself, not from a third snapshot (§7.1).
7. **PR F** (frame loads as queued navigations, umbrella `docs/plans/2026-12-window-load-waits.md`) no longer needs a full page render after a frame loads (§7.3).
8. **An observer notices a transition as the spec defines it**: by the threshold index and by `isIntersecting`, both stored in the registration (PR O, §6.3).
9. **An observer with no root, in a frame, gets the root from the page's thread** (PR 5, §6.4).

Principles behind this. One issue, one way: the builder is the only maker of a list, and both kinds of frame take one path. Concurrency by ownership and phases: each document gives its own list away, and the drawing side reads lists that were handed over (`docs/design/ja/06-thread-model.md` 6.2.3 and 6.2.4: the frame source receives display lists over a channel). ECS-native first: the identity of a frame is a component on its element, and the list, which is paint output and not a fact of the DOM, is not. HTML decides the order and that a document may be left out (§3).

## §1. Where things live

| File | Symbol | Change |
|---|---|---|
| `crates/api/elidex-api-observers/src/intersection/mod.rs` | `IntersectionObservation`, `gather_observations` | the registration holds the previous threshold index and the previous `isIntersecting` in place of the last ratio (PR O); a target's containers clip apart from the root (PR 5) |
| `crates/core/elidex-plugin/src/navigable.rs` | `NavigableId` | shared pointer identity for equality and hashing |
| `crates/core/elidex-ecs/src/dom/iframe_connection.rs` | `IframeConnection`, `EcsDom::iframe_navigable` (NEW) | the connection holds the id of its content navigable beside its token; made and cleared by `update_iframe_connections` |
| `crates/script/elidex-script-session/src/window_message.rs` | `NavigableId` | re-exported from `elidex-plugin` |
| `crates/core/elidex-render/src/display_list.rs` | `DisplayItem::Frame` (NEW) | replaces `SubDisplayList`; `IframeDisplayList` is deleted |
| `crates/core/elidex-render/src/picture.rs` (NEW) | `Picture`, `PictureUpdate`, `FrameChange { Shows, Ended }` (all NEW) | the page's list and the table `NavigableId` → `Arc<DisplayList>`; `Picture::apply` (NEW) takes one update |
| `crates/core/elidex-render/src/builder/walk.rs` | the iframe arm | emits `Frame` for an `<iframe>` with one box and a connection; reads no list |
| `crates/core/elidex-render/src/vello_backend.rs` | `build_scene`, `build_scene_with_transform`, `VelloRenderer::render` | take a `Picture`; the one arm looks the list up; a depth limit of `MAX_IFRAME_DEPTH` |
| `ipc.rs`, `content/iframe/types.rs` | `ContentToBrowser::Picture` (NEW), `IframeToBrowser::Picture` (NEW) | replace the two `DisplayListReady` variants; both carry a `PictureUpdate`. `IframeToBrowser::WantsAnimationFrame` (NEW) carries the wish for an animation frame apart from the picture; `BrowserToIframe::RootView` (NEW) carries the root of §6.4 |
| `content/mod.rs` | `ContentState::sent_list` (NEW), `send_picture` (NEW); the changes not sent yet are in `IframeRegistry` (PR 2's plan §2.1) | replaces `send_display_list` at its 26 call sites (verified 2026-12-26 via `git grep -c "send_display_list()"`, without the one hit in a test) |
| `content/mod.rs` | `ContentState::update_documents`, `ContentState::after_list` (both NEW) | the one function that updates the page and its frames; the part of `re_render` after the list (§6.1) |
| `content/scroll.rs` | `handle_wheel` | asks for the part after the list (§6.1) |
| `lib.rs` | the field `display_list` of `PipelineResult` | becomes `Arc<DisplayList>`; a build makes a new one |
| `lib.rs` | `listed_version`, `update_due`, `PipelineResult::needs_update` (all NEW) | the version of the document at its last update's list, the flag for every other reason, and the question (§6.2). They replace `ContentState::last_render_dom_version` and `InProcessIframe::needs_render` |
| `lib.rs` | `deliver_layout_observations` | asks whether the document is visible (PR 3) |
| `content/iframe/mod.rs`, `content/iframe/render.rs` | `IframeRegistry::remove`, `take_all`, `drain_frames`; `render_frames` (NEW) | the exits record `Ended` with the id that the entry holds; `re_render_all_iframes`, `set_iframe_display_list` and `cached_display_list` go |
| `content/iframe/thread.rs` | `iframe_thread_main`, `render_and_send` | the loop keeps the answer of `run_frame_turn` and updates only if the document needs it |
| `task_turn.rs` | `PipelineResult::update_frame` (NEW) | the update of a frame, in both kinds of thread: `render_after_tasks`, then its layout observations. `render_after_tasks` and `render_changed` stay as they are |
| `app/tab.rs`, `app/content_messages.rs`, `app/render.rs`, `app/inline.rs` | `Tab::picture` (NEW) | the tab and the inline mode hold a `Picture` and draw from it |

## §2. Invariants and where they meet

- **V1 Identity**: a reference names one content navigable. The id is made when the element is connected, stays while the frame changes documents, ends when the element is removed, and is equal to no other id in the process.
- **V2 Picture**: the drawing side holds only states that a content thread put together: the page's list and the table after a whole message.
- **V3 One path**: every list is made by the builder from its own document and reaches the table through the changes that the page's frame registry records.
- **V4 Order**: documents update in container order. A document updates only for a reason of its own, and its update delivers its own observers if the document is visible.
- **V5 Lifetime**: the table has an entry for a navigable only while the registry has an entry for it whose document has rendered.
- **V6 Whole update**: an update always builds the list of its document.
- **V7 No lost reason**: what changes a document after its last list was built is a reason for its next update, also when that update's own callbacks made the change. A reason ends with an update. HTML does not leave a change by a `ResizeObserver` for later: step 16.2 lays out again before the paint (`#11-resize-observer-no-loop-back`).

| Pair | Where they meet | What holds | Cell |
|---|---|---|---|
| V1 × V2 | the item and the table key | both are the same value; the drawing side never asks a DOM | R1 |
| V1 × V3 | a frame thread does not know its id | the page's thread knows the id from its own DOM and its registry when it drains the channel | X1 |
| V1 × V4 | none | the order comes from the tree position of the containers, not from ids | T3 |
| V1 × V5 | an element is removed and put back | the new connection has a new id, so an old entry can never show in the new box | N1, R16 |
| V1 × V6 | none | the id is no input of a list's content | – |
| V2 × V3 | a thread's list arrives at any time | it is recorded at the drain and goes with that turn's message; the box clips it | X3 |
| V2 × V4 | the page and a frame change in one turn | one message, sent after the last update of the turn | T2 |
| V2 × V5 | the page drops a frame | the list without the reference and `Ended` go together; each alone is also safe (§5.3) | R4 |
| V2 × V6 | `page` is absent in a message | the list on the drawing side is still the last one built, because no update ran | T1 |
| V3 × V4 | the same update function runs in two kinds of thread | the page's thread calls it in order; a frame thread calls it in its own turn | T4, X2 |
| V3 × V5 | two kinds of frame end | both end only through the registry's exits | R4, X4 |
| V3 × V6 | scroll patches a list after it was built | a document patches only its own list (`update_scroll_offset`), never a frame's | R9 |
| V4 × V5 | the page's update registers or retires a frame | a new frame updates after the page in the same turn; a retired one does not update | T10, X4 |
| V4 × V6 | the page is left out of a turn | nothing of the page is painted by a frame's update, so every page input needs its own reason (§7.2) | T7, T8 |
| V5 × V6 | an entry keeps a list alive | old pixels live until the entry is replaced or ends | R6 |
| V1 × V7 | a new navigable gets a new document | its first update is owed, because no update has built its list | T10 |
| V2 × V7 | a send between a change and the next update | it has the last list; the reason stays, so a later message has the change | T19 |
| V3 × V7 | a frame thread's reason | it is in the frame's own document, on its own thread; the page's thread never asks for it | X2, X6 |
| V4 × V7 | a callback of an update changes its document, or another one | the reason is kept in the document that changed, and the next pass over the documents serves it | T13, T19 |
| V5 × V7 | an entry leaves the registry with a reason | the reason goes with the document | – |
| V6 × V7 | the wheel patches or rebuilds a list outside an update | it does not write the version, so a change of the document stays a reason | W3 |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 2 | a container document comes before its frames; frames of one document in tree order of their containers | `render_frames` (NEW), `ContentState::re_render` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 3 | a hidden document is left out | `deliver_layout_observations`, `needs_update` (NEW), `advance_document_animation_frames` | ✗ (a hidden document still builds its list; the other three conditions have no counterpart here) | no |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 4 | a document with no visible effect and no animation frame callbacks is removed; it is kept | `needs_update` (NEW), `TurnRender` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 16, 19 | resize and intersection observations of each document that is updated | `update_frame` (NEW), `after_list` (NEW), `deliver_layout_observations` | ✓ | yes |
| WHATWG HTML §8.1.7.3 Processing model | update the rendering 22 | update the rendering of doc and its node navigable | `send_picture` (NEW), `Picture::apply` (NEW) | ✓ | no |
| WHATWG HTML §7.3.1 Navigables | the id of a navigable | a new unique internal value | `NavigableId`, `EcsDom::iframe_navigable` (NEW) | ✓ | no |
| WHATWG HTML §7.3.1.3 Child navigables | create a new child navigable | the element gets a content navigable | `update_iframe_connections` | ✓ | yes |
| WHATWG HTML §7.3.1.6 Navigable destruction | destroy a child navigable 3, 6 | the content navigable becomes null; its document is destroyed | `IframeRegistry::remove`, `FrameChange::Ended` (NEW) | ✓ | yes |
| WHATWG HTML §15.4.1 Embedded content | iframe | treated as a replaced element | the iframe arm of `builder/walk.rs` | ✓ | no |
| WHATWG HTML §8.9.2 Printing | printing steps 4 | the state of the relevant documents at this point is used | `build_paged_display_lists_interleaved`, `Picture` (NEW) | ✓ | no |
| Intersection Observer §2.2 The IntersectionObserver interface | *root intersection rectangle*, `rootMargin` | an implicit root observer; the root is a document; a target that is same origin-domain with the top-level origin, and one that is not | `deliver_intersection_observations`, the input of §6.4 | ✓ (PR 5) | yes |
| Intersection Observer §2.3 The IntersectionObserverEntry interface | `rootBounds` | the same two kinds of target | `intersection_entry_to_js` | ✓ (PR 5) | no |
| Intersection Observer §3.2.2 Observe a target Element | 2 | the registration starts with index -1 and `isIntersecting` false | `IntersectionObserverRegistry::observe` | ✗ (`isVisible`) | no |
| Intersection Observer §3.2.7 Compute the Intersection of a Target Element and the Root | 3.1, 3.4, 5 | the container is the document of a nested browsing context; a container with a content clip; the root | `gather_observations`, the input of §6.4 | ✗ (3.4 inside the target's own document, §8.2) | yes |
| Intersection Observer §3.2.10 Run the Update Intersection Observations Steps | 1 | observers with an implicit root belong to the top-level browsing context | `render_frames` (NEW) after `ContentState::re_render` | ✓ (PR 5) | yes |
| Intersection Observer §3.2.10 Run the Update Intersection Observations Steps | 11, 12 | edge contact counts; a target without area has ratio 1 or 0 | `gather_observations` | ✗ (two differences, §8.2) | yes |
| Intersection Observer §3.2.10 Run the Update Intersection Observations Steps | 13, 15, 16, 18 to 20 | an entry if the index or `isIntersecting` changed; both are stored each time | `gather_observations` | ✓ (PR O) | yes |

HTML step 2 orders the documents and says that each later step goes through them in that order. Steps 3 and 4 remove a document on its own, so a turn that updates a frame and not its page follows the text. HTML does not say what a frame's box shows between two documents; §5.3 decides it.

**Breadth**: K=2 specs, M=17 rows. **Split decision**: by rows this is one PR. It is split because it crosses seven invariants and six crates (§8).

### §3.1 User-input touch audit

| Input | Path | Effect |
|---|---|---|
| a click or key in a frame | the frame's own answer (§6.2) | that frame updates. The page updates only if the input changed it, for example its focus |
| scrolling the page with the wheel | `handle_wheel` on the page's list | a new page list with no page update; frame entries stay. The page's observers are asked and lazy frames near the viewport load, in the same turn (§6.1). From PR 5, a frame whose visible part changed and that has an observer with no root updates |
| script removes or moves an `<iframe>` | the connection, then the registry's exit | the id ends; the entry ends in that turn's message |
| script sets `src` | the frame's navigation | the same id; the entry ends with the old document and comes back with the new one |
| a page with very many frames | one entry for each registered frame | bounded by the registry, which is bounded as today |

## §4. The reference

| Candidate | Stays while the frame navigates | Unique outside one DOM | Ends with the navigable |
|---|---|---|---|
| `Entity` of the `<iframe>` | yes | no: every DOM has its own entities, and the table of a tab holds frames of several DOMs once frames nest | no: an element that is removed and put back is the same entity with a new navigable |
| document generation | no: a navigation would change the item, so the page's list would have to be built again for a change in the frame | yes | no |
| `NavigableId` | yes | yes | yes |

So the key is `NavigableId`. HTML gives every navigable an id that is "a new unique internal value" (§7.3.1), and a display item that says "this box shows that navigable" says what HTML's model says.

**Where the id lives.** Today `NavigableId` is made by the shell for the document that owns a registry (`WindowInbox`), and no `<iframe>` has one. `IframeConnection` (private to `elidex-ecs`) already is the fact "this element has a content navigable": it is set at connection and cleared at removal. The id joins it there, written by the same function. This is the component rule of the project: the value is `Send + Sync`, it is a fact of one entity, and it is no handle into a VM.

- The token of the connection (the outer `Arc<NavigableId>`) and the id stay two values. The token tells a sender that the connection has ended by having no owner left, so it must not be cloned. The id is cloned into items, tables and routes.
- At `6afb86612`, PR 1 replaces all 19 calls to `iframe_incarnation` with `iframe_navigable` and removes the numeric identity.
- `elidex-plugin` defines `NavigableId` so readers can share the type without depending on DOM storage. Both `elidex-ecs` and `elidex-script-session` re-export it.
- **One navigable has one id.** A frame gets its id from the connection of its `<iframe>`, and nothing else makes one for it. Two other places make an id today, both in `content/iframe/messages.rs`:
  - `WindowInbox` makes one for the document that owns a registry. Today that is only the page, so this is the id of the top-level navigable, and it stays where it is. When a frame owns a registry (`#11-nested-iframe-loading`), its `WindowInbox` takes the id of the frame's connection and makes none. That slot's plan carries this rule.
  - `WindowInbox::register` makes a placeholder for `top` when the parent is not the top document. No document has nested frames today, so it is not reached. It names no navigable. `#11-nested-iframe-top-message-delivery` replaces it with the id of the top-level navigable.
- The id is a pointer identity, so it is unique in one process. Its inside is private. When frames move to another process, the id gets a value that can cross, in this one type.

**The builder.** It emits `Frame` for an `<iframe>` that has one box and a connection. It does not ask whether a list exists. So registering a frame, loading it and painting it change nothing in the page's list, and the second build at the end of `ContentState::re_render` is not needed for frames. It goes in PR 3 and not before: it also paints what observers' callbacks and `load` listeners changed after the first build, and only `update_due` (§6.2) tells the next turn about that (PR 2's plan §2.3). Layout makes no boxes below an `<iframe>` (`is_replaced`, HTML §15.4.1), so nothing else was painted there before.

## §5. One picture

### §5.1 The message and the table

`PictureUpdate { page: Option<Arc<DisplayList>>, frames: Vec<(NavigableId, FrameChange)> }`. `Picture::apply` replaces the page's list if one came, then applies the frame changes in order. The tab keeps one `Picture` and draws it. Nothing else changes the table.

- **Has the page's list changed?** No flag answers that. The field `display_list` of `PipelineResult` is an `Arc`; the builder makes a new one, and `update_scroll_offset` goes through `Arc::make_mut`. `ContentState::sent_list` keeps the `Arc` sent last, and a different pointer means a new list. A send no longer copies the list; a scroll patch copies it once, because the drawing side holds the old one.
- **A send with nothing new sends nothing.**
- **The content thread keeps no table.** A frame's list goes from its pipeline into the registry's record and then to the tab. The field `display_list` of `OutOfProcessIframe`, `cached_display_list` and `IframeDisplayList` have no reader left and are deleted in PR 2.

### §5.2 The same path

| Kind | Who builds | How the list reaches the message |
|---|---|---|
| the page | `ContentState::re_render` | `send_picture` compares the pointer |
| a frame in the page's thread | `update_frame` (NEW) of its pipeline, called by `render_frames` | `render_frames` records `Shows` under the id of the element; `register_iframe_entry` records the list of the initial scripts in the same way |
| a frame in its own thread | the same function, in `iframe_thread_main` | the thread sends a `PictureUpdate` whose `page` is its own list; `drain_frames` records it as `Shows` under the id of the element, if the entry is current |

A frame thread's update has a `frames` part for its own frames. It is empty today, and `drain_frames` passes it on unchanged when frames nest.

The table shows the end of the program. Between the PRs:

- **PR 2 to PR 3.** A frame in the page's thread still updates inside the page's update and before it. Registration comes after that point. So `register_iframe_entry` itself records `Shows` with the list that `run_initial_scripts` built, and a new frame's first list is in the message that has its reference. PR 3 keeps this record, because a new page's first message is sent before any update (§6.1). `render_frames` then runs after the rescan, and the list of a frame's first update takes the place of the recorded one if both fall in one turn.
- **PR 2 to PR 4.** A frame thread sends its list as today, every 16 ms. `drain_frames` takes the message and keeps nothing of it, so the tab is not repainted at that rate. PR 4 makes the thread send only what changed, and records it.

**The wish for an animation frame is a message of its own.** Today `DisplayListReady` also carries `needs_animation_frame`, which the page's loop reads through `any_iframe_needs_animation_frame`. It starts true for a frame thread. If it stayed in the picture, a frame that sends no picture could not take it back. So PR 2 gives it its own message, `WantsAnimationFrame(bool)`. The thread keeps the last value it told, true at the start as on the page's side, and sends the new value after a turn in which it changed.

A frame thread delivers when it has rendered, so the picture pairs the page's list with the newest list each thread has delivered. Every frame is laid out for 1024 x 768 (`DEFAULT_VIEWPORT_WIDTH`, `DEFAULT_VIEWPORT_HEIGHT`), in both kinds of thread; no code sends `BrowserToIframe::SetViewport`. The box clips the result.

### §5.3 The lifetime of an entry

The rule: an entry holds the list of the navigable's active document. It ends when that document is unloaded or destroyed.

| Event | What happens | Where |
|---|---|---|
| the element is removed | the connection is cleared at once; the rescan retires the entry and records `Ended`; the page's new list has no reference | `IframeRegistry::remove` |
| the page navigates, or is closed by script | every entry is taken out, and each records `Ended`; the new page's list follows in the same message | `take_all` |
| the frame navigates | the old document's list ends when the registry entry is taken out; registering the new document records `Shows` under the same id, and so does its first update | `remove`, then `register_iframe_entry`, then `render_frames` |
| a frame thread replaces its own document | its next update replaces the list. This row goes with the frame thread's own loader (§7.4) | `drain_frames` |
| the tab is closed | the `Picture` is dropped with the tab | ownership |
| a frame thread is gone without being told to end | its channel is closed. The registry entry stays until one of the exits takes it out, so the last list stays. `drain_frames` sees the closed channel and sets the wish for an animation frame to false; a thread that is gone asks for nothing | `drain_frames` |
| the content thread ends first | the tab keeps its last picture whole, as it keeps the last list today | `app/content_messages.rs` |

**The order of an unload** is the one that `docs/plans/2026-12-unload-at-commit.md` decided (#1366). This program adds no step to it; it only records `Ended` where an entry leaves the registry.

| Path | Order on main | Where `Ended` is recorded |
|---|---|---|
| the page commits (`PipelineResult::unload_with_frames`, `unload_frames`) | take every entry out; destroy the frames whose element is gone, without an event; unload the connected frames in tree order; the page's own `unload`; publish the new document | at the first step. No send happens before the new document's first list is built, so `Ended` and the new page's list are in one message |
| a frame navigates (`try_load_iframe_entity`) | ask; load; `remove`; unload the old document; `clear_shown_frame`; register the new entry | at `remove`. If the load gives no document (a 204 answer), `remove` is not reached, and the entry and its list stay. If the new document updates in the same turn, the message has `Ended` and then `Shows` for one id, and `Picture::apply` keeps the last |
| the element is removed (`retire_iframe_connection`) | `remove`; destroy, without an event | at `remove` |

`clear_shown_frame` does two things today. `Ended` replaces the half that clears the list; the half that moves focus stays. `destroy_all` also goes through `take_all`.

`Ended` is recorded inside the registry's two exits, so no caller can forget it. It uses the id that the registry entry holds, not the id of the element: when the entry leaves, the connection of a removed element is already cleared, and an element that was put back already has a new one. Both orders of a late message are safe: a reference with no entry draws nothing and pushes no layer, and an entry with no reference is not drawn.

### §5.4 The drawing side

`build_scene_with_transform` keeps its one arm: the transform is the current one with the offset, one clip layer, then the list, with the culling rectangle cut to the clip. Only the source of the list changes. The recursion counts its depth and stops at `MAX_IFRAME_DEPTH`, so a table that refers to itself cannot hang the drawing side.

- **Scroll**: `update_scroll_offset` patches the items of one list. A frame's scroll offset is in the frame's own list. Unchanged.
- **Hit test**: reads boxes, never a list (`git grep -c -w SubDisplayList -- crates/layout` gives 0; the control `LayoutBox` hits). Unchanged.
- **Print**: `build_paged_display_lists_interleaved` uses the same walk, so a page list holds the same reference. Who prints draws each page against a `Picture` taken at that point (HTML §8.9.2 step 4). `build_paged_pipeline` has no caller in the shell today; cell R11 covers the builder and the lookup.
- **Inline mode**: it loads no frames. It holds a `Picture` with an empty table and draws through the same function, so a reference draws nothing there.
- **Tests** that looked into a `SubDisplayList` read the frame's list from the `Picture` by the element's id.

## §6. A turn

### §6.1 The render phase

A turn of a document and its update are two things. `docs/plans/2026-12-document-turn-and-network-receiver.md` lands before this program and gives the first one form: `PipelineResult::run_turn` (planned) runs the tasks, due timers, network events and worker messages of one document and says through its `TurnRender` whether the document must be rendered. `iframe::run_frame_turn` (planned) does it for a frame of either kind and returns the answer. This program builds on that. It adds no second turn and no second judgement. It decides what happens with the answer.

Today a frame in the page's thread is updated only inside the page's `re_render`, before the page, and `any_iframe_needs_render` makes the page update. The only reason for both was that the page's list held the frame's list.

After PR 3, the update phase, step 5 of `pump_turn_within`, comes after the turns of the page and of its frames. `ContentState::update_documents` (NEW) does the first two steps:
1. If the page needs an update (§6.2), run `ContentState::re_render`. It is the page's update: flush, focus fixup, style and layout unless `current` of `Screen` holds, the list, scroll clamp, and then the part after the list. If the page needs none and was scrolled by the wheel since its last update, run only the part after the list.
2. `render_frames`: for each current frame in the page's thread that needs an update, in the order of `document_order_key`, run `update_frame` (NEW) and record `Shows`.
3. `send_picture`, which sends if the page's list is new or a change is recorded. `drain_frames` recorded them earlier in the turn for frame threads.

`ContentState::re_render` gets one caller, `update_documents`. Every other place that calls it today calls `update_documents`, and sets the page's flag first: the input handlers, the arms of `handle_message` for a viewport, for device facts and for visibility, `load_initial_document`, `content_thread_main`, the scroll restoration of `replace_document`, `same_document_step`, and the helpers of the tests. It is not set for an event that is routed to a frame, nor for a frame that was navigated (below). The plan of PR 3 lists them all. They send afterwards, as today. A handler that changed the page sets the page's flag first, so for it nothing changes. A click or a key that is routed to a frame does not set it: the handler takes `TurnRender::before_script` on the page before the routing, and adds the answer after it. The page's focus is in that comparison, and so is what the page's own `blur` and `change` listeners did. Today `handle_click` renders the page after every routed click, and `handle_key` after a routed key that a listener could see.

- **The part after the list** is `after_list` (NEW), the tail of today's `re_render`: the page's layout observations, the rescan of frames if the tree changed, and `check_lazy_iframes`. It has two callers, `re_render` and `update_documents` after a wheel scroll.
- **The wheel.** `handle_wheel` patches the page's list, or builds it once when the page leaves offset 0, and sends it. That stays, with no page update. Today nothing after the list runs, so a lazy frame that was scrolled into view does not load, and the page's own `IntersectionObserver` is not asked. PR 3 lets `handle_wheel` note the scroll; the same turn then runs `after_list` once. If the page needs an update anyway, the update includes it. The list that the wheel builds does not count as an update (§6.2).
- **Order.** The page comes before its frames, and the frames follow the tree order of their elements (HTML step 2). `advance_document_animation_frames` already uses this order for steps 11 and 14.
- **A frame that `window.open` or a link navigated.** `route_window_opens` reports it as `navigated_iframe`, and the named target of a link calls `re_render` itself (`link_nav.rs`). Today both make the page render. The page's list holds no frame's list any more, so PR 3 takes this reason away; the frame has its own.
- **Focus.** `reconcile_focused_iframe` runs once, in `update_documents`, after the page and directly before the frames, so a frame that lost focus is painted without it in the same message. It sees what a script, the focus fixup of the page and a layout observer of the page moved. It also runs if the page needs no update: a click in a frame can end with the page's focus where it was, because a `blur` listener of the page took it back, and then the frame has to lose the focus that the click gave it.
- **A frame registered by the rescan** updates in step 2 of the same turn. Its first list goes out with the page's list.
- **A new page.** `replace_document` sends the list that the initial scripts left, as today, and with it the lists that registration recorded for its frames. The page and its frames update in the next step 5.

### §6.2 Who decides

**One question.** `PipelineResult::needs_update` (NEW) is true if one of these holds:

- the version of the document is not the version at its last update's list (`listed_version`, NEW), or no update has built a list yet;
- a scroll is pending, or a canvas is dirty;
- the document is visible and has an observer target that was not reported yet (§6.3);
- its flag `update_due` (NEW) is set.

It is asked in the same way for the page, for a frame in the page's thread and for a frame in its own thread.

**The version** moves from `ContentState::last_render_dom_version` to `PipelineResult`, so every document has one. Each of the two updates, `crate::re_render` and `ContentState::re_render`, writes it directly after its paint: after the focus fixup, whose changes are in the list, and before any observer callback, the rescan and the `load` listeners that the rescan can run. The unload prompt paints without the settling. A paint alone is no update and writes nothing. `ContentState::re_render` compares the new value with the one before to see if the tree changed for the rescan. A new document starts with none, so its first update is owed; `needs_render: true` in `make_in_process_entry` says this today. Neither the list that `run_initial_scripts` leaves nor the one that the wheel builds writes the version, because no update ran for them.

**The flag** is for what the version does not show. Two rules say who raises it. The places named are examples; the plan of PR 3 counts them all, with the calls of `re_render`, the writers of `needs_render`, and the calls of the engine that can run script.

1. **All script that runs in a document runs between a baseline and its comparison**, and the answer goes into the flag of that document. In a turn this is the `TurnRender` of `run_turn`, which also answers yes for a due timer and for any queued task that is not a window message. Outside a turn it is `before_script`: input, a frame's `load`, `beforeunload`, `popstate` and `hashchange` (`same_document_step` delivers `hashchange` after its render), the observer callbacks of an update, and each arm of `handle_message` that runs script (`StorageEvent`, `IdbVersionChange`, and the four `Sw` arms that settle a client). For observer callbacks the baseline is taken only if the document has an observer target.
2. **The engine raises it where it changes what a document paints and the version does not move**, as it renders or sets `needs_render` there today:
   - an animation frame: the answer of `advance_animation_frame`, because a running animation changes nothing that `TurnRender` compares;
   - the caret, when `update_caret_blink` changes it;
   - a focus that moves in another document: `blur_iframe_focus` raises the flag of the frame that loses it;
   - a new viewport, new device facts, a restored scroll, and a document that becomes visible;
   - an input handler for an event of its own document.

An update clears the flag before it does anything else, so a reason that is raised during the update stays. So a `beforeunload` listener that changes its document, before a load that gives no document, is painted by the next update. The focus fixup asks again after it ran (`focus_needs_fixup`, NEW): a listener of the fixup can focus another control and disable it, and the version of that update already includes the change.

`render_changed` goes on reading the version, a pending scroll and a dirty canvas for its own callers, so two functions look at these three facts until the second driver ends (`#11-app-mode-second-navigation-driver`). The plan of PR 3 gets a cell that both give the same answer for them.

| Document | Who sets the flag | Who asks |
|---|---|---|
| the page | `run_turn` with the page's `TurnRender`, in `pump_turn_within`; the handlers | step 5.1. PR 3 takes `any_iframe_needs_render` out of the page's answer |
| a frame in the page's thread | `run_frame_turn`, called by `run_frame_turns` (planned); the routed input | step 5.2 |
| a frame in its own thread | `run_frame_turn`, called by `iframe_thread_main`; the arms of its loop | the same loop: from PR 4 it asks at each frame interval, and updates and sends only if the answer is yes |

Today a frame thread renders and sends every 16 ms whatever happened. Nobody reads the result. After PR 4 the tab would repaint at that rate, so PR 4 puts the answer to use. A new viewport, a click, a key, an animation frame and a navigation of the thread's document each set the flag too; the plan of PR 4 lists every arm of that loop.

**The wait.** A reason that is left after step 5 came from the update's own callbacks or from the end of the turn. HTML serves it at the next rendering opportunity. So `idle_wait_timeout` waits at most for the rest of the frame interval while the page or a frame in its thread needs an update, as it does for an animation frame. Today the wait is zero for a frame, and up to the poll interval of 100 ms for the page. A zero wait would let a callback that always changes its document run without a pause. An update of a frame sets the time of the last frame, as an update of the page does. A reason that is left (`needs_update`) is also one of the conditions for taking the next frame. It does not wake the loop earlier, but a turn that something else wakes serves it.

**Two callers that are no part of this.** `render_after_tasks` also serves app mode (`App::pump_inline_tasks`) and `finish_static_tasks`, which `build_pipeline` uses. Both ask `pump_host_turn`, whose answer is that of `TurnRender` alone; both stay as they are. Neither delivers observers today, and this program does not change that. So the delivery is in `update_frame`, not in `render_after_tasks`. App mode calls `crate::re_render` and so writes the version, which nothing reads there. The end of that second driver is `#11-app-mode-second-navigation-driver`.

### §6.3 Observers

`deliver_layout_observations` has one caller today, `ContentState::re_render`. So a frame's own `ResizeObserver` and `IntersectionObserver` are never delivered. HTML runs steps 16 and 19 for each document in the list. `update_frame` delivers them from PR 3 on, in both kinds of thread. That the two engine calls work on a frame's pipeline was read, not run; the plan of PR 3 confirms it first.

**Hidden documents.** HTML step 3 removes a hidden document before any later step. Today the page's observers are called while it is hidden. From PR 3 on `deliver_layout_observations` itself asks if the document is visible, so the rule holds for the page and for both kinds of frame. A hidden document can be updated without its observers being asked. So when a document becomes visible again its flag is set: by the `VisibilityChanged` handler for the page and the frames in its thread, by the same arm of the loop in a frame thread.

**A transition (PR O).** The spec keeps two values in the registration, `previousThresholdIndex` (-1 at the start) and `previousIsIntersecting` (Intersection Observer §3.2.2 step 2). It queues an entry if the new value of either differs, and stores both each time (§3.2.10 steps 13, 15, 16, 18 to 20). `gather_observations` keeps the last ratio, and only when a threshold was crossed. This is a defect against the spec in two ways:
- A target with ratio 0 and an observer with threshold 0.5 gets no first entry, and its registration never records that it was asked.
- With threshold 0 the ratios 0 and 0.3 are on the same side, and so are two ratios of 0 with and without edge contact. So a change of `isIntersecting` gives no entry.

PR O stores the two values and compares them. It changes only the crate `elidex-api-observers`. `isVisible` (steps 14, 17 and 21) is not part of it. PR O comes before PR 3, because PR 3 asks which targets were not reported yet, and only with PR O does the first update answer that for every target.

**A target that was not reported yet is a reason.** The page's update no longer runs for a frame's sake. A page that calls `observe()` in a turn that changes nothing else (the `load` listener of an `<iframe>` is such a turn: `fire_finished_frame_loads` uses `before_script`) gets its first callback today only if a frame happens to need a render in that turn. So `needs_update` asks for such a target. The query is `has_unreported_target` (NEW) in `elidex-api-observers`. It reads the DOM only: the previous values of an intersection registration (none) and the last size of a resize registration (none). It needs no look at the registry, because a component never names an observer that is gone. It counts only in a visible document, because only there does an update end it.

**An `IntersectionObserver` with no root.** The spec treats it "as if the root were the top-level browsing context's document" (Intersection Observer §2.2, *root intersection rectangle*), and its steps run with the top document (§3.2.10 step 1). `deliver_intersection_observations` uses the viewport of its own VM. In a page that is the same thing; in a frame it is the frame's viewport. PR 3 delivers with that viewport. Every observer whose root is an element of the frame is then right. PR 5 makes the root right (§6.4). Until then:
- a frame below the visible part of the page answers `isIntersecting: true`;
- `rootBounds` has the size of the frame's viewport, which is 1024 x 768 whatever the size of the box (§5.2), and `rootMargin` moves the edges of that viewport;
- a target that is outside the box and inside that viewport counts as visible;
- scrolling the page alone calls no observer in the frame.

### §6.4 The root of an observer in a frame (PR 5)

**What the spec asks for.** Three rules of Intersection Observer meet here.

- §3.2.7 clips by the containers first and by the root last. Step 3 runs "While container is not root". Its step 3.1 is: "If container is the document of a nested browsing context, update intersectionRect by clipping to the viewport of the document". Its step 3.4 applies the clip of a container that has one. Step 5 then intersects with the root intersection rectangle, which `rootMargin` has expanded. §2.2 adds the note: "rootMargin only applies to the intersection root itself."
- §2.2 names a target "whose relevant settings object's origin is same origin-domain with the top-level origin" a same-origin-domain target, and any other a cross-origin-domain target. On `rootMargin` it says: "These offsets are only applied when handling same-origin-domain targets; for cross-origin-domain targets they are ignored."
- §2.2 also counts every target of an observer whose root is an element as a same-origin-domain target. So this section is only about observers with no root.
- §2.3 on `rootBounds`: "For a same-origin-domain target, this will be the root intersection rectangle. Otherwise, this will be null."

So one rectangle that is already cut by the root is not enough: a target just outside the root would be lost before `rootMargin` could reach it.

**The input.** A frame's update gets a `RootView` (NEW), in the coordinates of the frame's viewport; the frame adds its own scroll offset.

| Part | Same origin-domain with the top document | Any other origin |
|---|---|---|
| the clips of the containers between the frame's document and the root | the content box of the `<iframe>`, and the clip of each container of that element that has one | the same, and also cut by the top document's viewport |
| the root rectangle before `rootMargin`, in the frame's coordinates | the top document's viewport | not sent |
| the root rectangle in the root's own coordinates, for `rootBounds` | the rectangle that an observer of the top document itself reports, before `rootMargin` | not sent |

- **The result for a target.** With a root rectangle: `isIntersecting` compares the target with the root expanded by `rootMargin` (§3.2.10 step 11), the intersection rectangle is the target cut by the clips and then by that expanded root, and `rootBounds` is the third part, expanded in the same way. Without one: `isIntersecting` and the intersection rectangle come from the clips, `rootMargin` has no effect, and `rootBounds` is null. The page's thread decides which parts to send; the receiver has nothing to leave out.
- **The origin of the document decides, never the thread it runs in.** A `srcdoc` or `about:blank` document is built in the page's thread and can have an opaque origin (`parent_inherited_origin`: the sandbox, `credentialless`), and so has an error document. The comparison is between the origin of the frame's document and that of the top document. It is *same origin*, because the engine has no `document.domain`; whoever adds that changes this comparison.
- **The frame's own part of the clip is the content box of its element.** That is what the page shows of the frame's viewport. The size that the frame is laid out for does not enter the calculation, so PR 5 does not wait for `#11-iframe-build-viewport`.
- **A frame without a box** has no place in the page, so the root rectangle has no counterpart in it and the clips leave nothing: its targets answer `false` with ratio 0.
- **Who computes it.** The page's thread, after the page's update or after `after_list`, because only then are the boxes and the scroll offset of that turn known. That is the order of §6.1.
- **How it arrives.** A frame in the page's thread reads it in `render_frames`. A frame in its own thread gets it in a message of its own, `BrowserToIframe::RootView`, sent when the value changed. A thread that has no value yet does not ask its observers without a root, and their targets are no reason for an update until the value is there.
- **A new reason.** If the value changed since the frame's last update and the frame has a target of an observer with no root, the frame updates. So a scroll of the page updates such a frame, and no other.
- **Slots.** PR 5 closes `#11-frame-intersection-observer-implicit-root` and `#11-intersection-observer-cross-origin-rootbounds`.

PR 5 is separate from PR 3 because its axis is another one: PR 3 gives each document its own reasons, and PR 5 carries a fact from one document to another, across threads.

## §7. What this means for the neighbours

### §7.1 `RenderInputs` and `Inputs`

Two sets of inputs, asked for each document. `RenderInputs` (`task_turn.rs`): did this piece of script change something to paint? The answer goes into the document's flag, and `needs_update` (§6.2) adds what the document itself shows. `Inputs` (`screen.rs`): inside the update, must style and layout run? Both look at `FormControlState`, at different facts, as the comment above `Inputs` says. No third snapshot is added: `listed_version` is one number. `render_changed` keeps its own look at the version, the scroll and the canvas, because app mode and `finish_static_tasks` have only that question. Whether the page's list goes to the drawing side is the identity of the list (§5.1), and whether a frame's list goes is whether the frame updated. That comment gets one sentence: "A frame is a document with its own answers; no document answers for another."

### §7.2 Image pixels

#1371 took the pixels out of `Inputs` because every render builds the list, and the list reads the pixels. V6 keeps that true: an update never skips its list. What changes is that the page's update can be left out of a turn. So the pixels of a page are painted only when the page has a reason of its own. `has_dirty_canvas` is such a reason and `needs_update` asks it for each document. The plan of PR 3 lists every writer of `ImageData` outside the canvas path and shows the reason that follows each write; a writer without one gets one in that PR. If a later change lets an update skip its list, that change must compare the pixels.

### §7.3 PR F

PR F loads one frame at the end of a turn and decided that a loaded frame asks for a full render of the page, because a shorter render would leave out observer callbacks. With PR 3 that decision becomes: **a loaded frame updates itself, and the page updates only for a reason of its own.**

- **Where the flag is.** PR F's own plan (`2026-12-window-load-f-frame-navigation.md`, not on main) describes a flag `frames_changed` and a cell that counts one build of the display list for a load. `docs/plans/2026-12-window-load-waits.md` has neither. That plan is where both are changed after PR 3; nothing of them comes into this program. The cell becomes: the page's `RENDER_PASSES` does not move.
- The flag is not needed. A new frame has its own reason (no update has built its list), a retired frame records `Ended`, and a recorded change is what sends.
- The observer callbacks that the full render delivered are covered by §6.3.
- PR F moves the check of lazy frames to its own step of the turn. It then leaves `after_list`, and cell W1 stays as it is.
- **Order: PR 3 lands first, then PR F.** So PR F does not add the flag or the second build after the rescan, and its time is measured again on main after PR 3. After PR F comes the small PR for "`src` is set to the value it has", then PR 4 and PR 5. The registry's exits and `render_frames` are the meeting points.

### §7.4 Other pieces of work

- **Opacity groups** (in review; `PushOpacity`, `PopOpacity`). An `<iframe>` with opacity gives `PushOpacity`, `Frame`, `PopOpacity`. The frame's list is drawn inside the group's layer, and the frame's own groups open and close inside its list. That work's `opacity_bounds` reads the `clip` of the item, which stays in the page's list. Its `grouped_items` names every item kind, so the later of the two PRs renames one arm. Both edit `builder/walk.rs`, `display_list.rs` and `vello_backend.rs`: PR 2 starts from a main that has the opacity PR.
- **One turn for every document** (planned, `docs/plans/2026-12-document-turn-and-network-receiver.md`; it lands first). §6 is written on its shape. It gives frames network events and worker messages, so a frame has more reasons to update without its page: each of them renders the page again until PR 3. This program changes what its callers do with the answer of `run_frame_turn` (it goes into the frame's flag) and leaves the function as it is. The base for their code cites is main after that work.
- **The unload order** (`docs/plans/2026-12-unload-at-commit.md`; its PRs 0 to 2 are on main, the last with #1366). §5.3 says where `Ended` goes in that order. Its PR 3 asks the user before a page is left; it adds no exit to the registry.
- **A frame that navigates itself** (`#11-frame-cannot-navigate-itself`; its plan is not on main). Four faces, and that plan states the same four:
  - *The answer of a turn.* That program makes `run_frame_turn` return `FrameTurn { needs_render, request }` (planned) in place of a bool. This program reads `needs_render` and never `request`. The PR that lands second changes the pattern at the call sites.
  - *Who paints the new document.* The page's thread loads it, and the new document's first update is owed. Before PR 3 the page renders in that turn and paints the frame. From PR 3 on, only the frame updates, and its list goes out under the frame's id. A cell of that program that reads "the page's display list" reads the picture after PR 2.
  - *The id.* It is on the connection, so a new entry for the same element keeps it (V1).
  - *A frame thread that replaces its own document.* That program deletes the thread's own loader. After it, the frame leaves and enters the registry like any other, so the row of §5.3 and cell X5 become the row above them. The PR that lands second removes them.
- **The order of updates over documents** (`#11-cross-document-rendering-order`). Its text names two differences from HTML: the frames in the page's thread update before the page, and one whole update runs for each document where HTML runs each step over all documents. PR 3 removes the first one. The second stays, and so does the own clock of a frame thread (§8.2). Script can see the second one only between documents of one thread. The slot asks for a probe of the observable order first. PR 3's cells T2 and T3 are that probe for the order of updates, and its plan adds a record of the order of observer and fixup callbacks in a page and one frame, so that the slot is judged on a measurement.
- **Rendering once for each input message** (planned; it moves the handlers' renders into the loop's render phase). Both touch `ContentState::re_render` and the call sites of the send. This program changes what a send carries, and that a routed event renders the page only for the page's own reason; it does not move a handler's render. Whichever lands second is a rename at fewer or more sites; there is one send function before and after.

## §8. The PRs

| PR | Content | Depends on | Hot path |
|---|---|---|---|
| 0 | split `viewport_tests.rs` (1367 lines), which PR 2 edits at 31 places (verified 2026-12-26 via `git grep -c DisplayListReady`); no other change | – | no |
| 1 | `elidex-plugin` defines `NavigableId`. The connection holds it, `iframe_navigable` returns it and the registry compares ids. | – | no |
| O | the transition of an `IntersectionObserver` target: §6.3. Only `elidex-api-observers` | – | no |
| 2 | the reference and the picture: the item, `Picture`, the builder arm, the backend, both messages' type, the record of changes, the tab, inline mode, print, the tests. Frames in the page's thread go through the table, and registration records their first list. The wish for an animation frame gets its own message; the list field of `OutOfProcessIframe` goes. A page still renders when a frame does | 1, 0, the opacity PR | yes |
| 3 | the turn: §6. The second build at the end of `ContentState::re_render` goes. `render_frames` after the page, `update_frame` in both kinds of thread, `needs_update` with the version in `PipelineResult`, routed input, the wheel, observers in a frame and not in a hidden document | 2, O, one turn for every document | yes |
| 4 | frame threads: the thread's loop uses the answer of `run_frame_turn`; `drain_frames` records its list; a thread that is gone. `BrowserToIframe::ParentWaits` goes, which holds a thread's lists back while the parent asks the user, once only the newest list is kept | 3 (`needs_update`, `update_frame`), one turn for every document | yes |
| 5 | the root of an `IntersectionObserver` with no root, in a frame: §6.4. Closes `#11-frame-intersection-observer-implicit-root` and `#11-intersection-observer-cross-origin-rootbounds`. Does not depend on `#11-iframe-build-viewport` | 3, 4 | yes |

The unload PRs that §5.3 builds on are on main. **Order**: 0, 1, 2, 3, with O at any time before 3, then PR F and the small PR for `src` (§7.3), then 4, then 5.

PR 2 cannot be cut into "render crate" and "shell": with the item changed and no table fed, frames would be blank, and keeping `SubDisplayList` beside `Frame` for a while is the two-ways state that the project does not keep. PR 4 uses the question and the frame's update that PR 3 makes. PR O is a PR of its own because its axis is one registration in one crate, and it is a fix for a page without frames too.

File lengths at the base: `content/mod.rs` 901, `content/event_loop.rs` 852, `content_tests.rs` 957, `app/mod.rs` 961, `content/event_handlers.rs` 977, `lib.rs` 913, `crates/core/elidex-render/src/builder/walk.rs` 781, `crates/core/elidex-render/src/vello_backend.rs` 698. Each PR's plan counts again and splits first where a file would pass 1000.

### §8.1 What a page or a user can observe after each PR

| After | Difference from before |
|---|---|
| PR 0, PR 1 | none |
| PR O | An `IntersectionObserver` calls back in two cases where it did not: the first time for every target, whatever the thresholds, and when `isIntersecting` changes and the ratio stays between the same thresholds |
| PR 2 | none in pixels, except that a frame's first list can come one turn earlier. The time of a send is shorter (no copy of the list) |
| PR 3 | (a) A frame's `ResizeObserver` and `IntersectionObserver` callbacks are delivered; before, never. (b) When a page and its frame update in one turn, the page's observer and fixup events come before the frame's; before, after. (c) A turn in which only a frame changed runs no page render, so the page's observers are not asked in it. (d) A first observer callback comes also when nothing else changed. (e) A frame that lost focus by the page's focus fixup is painted without focus one turn earlier. (f) A click or key in a frame runs no page render of its own. (g) A wheel scroll loads lazy frames near the viewport and calls the page's `IntersectionObserver` in the same turn. (h) Layout observers are not called in a hidden document. (i) What an observer callback changes in its document is painted at the next frame interval; a page waits up to 100 ms for it today. For a `ResizeObserver` that is still a defect against HTML §8.1.7.3 "update the rendering" step 16.2, which lays out again in the same update (`#11-resize-observer-no-loop-back`) |
| PR 4 | A frame in its own thread is painted. Before, its box was empty. It is repainted when it changes, with a delay of up to the page loop's idle poll (100 ms) |
| PR 5 | An `IntersectionObserver` with no root, in a frame, answers for the top-level viewport: a frame that is not visible in the page answers `false`, a scroll of the page can call it, and `rootBounds` is the page's viewport for a target that is same origin-domain with the page, else null |

### §8.2 Known differences that stay

- HTML runs each step for all documents before the next step. The updates here run document by document, so a page's intersection callbacks come before a frame's resize callbacks: the rest of `#11-cross-document-rendering-order` after PR 3.
- A frame thread's message does not wake the page's loop, so its picture waits for the idle poll, at most 100 ms. PR-5 of `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md` (`#11-webcrypto-ops-not-in-parallel`) gives the loop one wake and removes the poll. The channel of `IframeToBrowser` has to use the same wake.
- Every frame is laid out for 1024 x 768, whatever its box: `#11-iframe-build-viewport`.
- From PR 3 until PR 5, an `IntersectionObserver` with no root uses the frame's own viewport inside a frame (§6.3): `#11-frame-intersection-observer-implicit-root`. The text of PR 3 says so.
- `gather_observations` applies no clip of a container inside the target's own document (Intersection Observer §3.2.7 step 3.4), in a page and in a frame. The receiver is `#11-intersection-observer-algorithm-conformance`.
- After PR 5, in a frame of another origin, a target that is outside the part the page shows and inside the top document's viewport answers `isIntersecting: false`. §3.2.10 step 11 compares the target with the root only, which gives `true`; the ratio is 0 in both. The receiver is the same slot.
- A target without a box answers ratio 0 and `isIntersecting: false`. Its bounding box is an empty rectangle at the origin, so §3.2.10 steps 11 and 12 give `true` and ratio 1 when the root touches that point. PR O keeps today's answer and only makes sure that the entry comes. The receiver is the same slot.
- A hidden document still builds its list when it has a reason. HTML leaves it out of the update as a whole (step 3). Nothing of that list is shown while the document is hidden, and its observers and animation frame callbacks do not run.

## §9. Cells, mutants and timing

Each cell has a mutant that turns only that cell of its PR red, unless it says "guard" or the paragraph below the tables names another cell. A guard has no mutant of its own. "Red on main" is stated where it holds.

**PR 1**

| | Act | Expected | Mutant |
|---|---|---|---|
| N1 | connect an `<iframe>`, remove it, put it back | an id, none, a different id | the id is kept on the element |
| N2 | set `src` twice | the same id | the id is made for each load |
| N3 | two DOMs, an `<iframe>` in each with equal `Entity` bits | different ids | the id is derived from the entity |
| N4 | keep a clone of the id, remove the element | `iframe_connection_check` gives false | the id is used as the token |
| N5 | an `<iframe>` in a cloned, inert document | no id | the id is made at element creation |

**PR O** (in `elidex-api-observers`; `isVisible` is not looked at)

| | Act | Expected | Mutant |
|---|---|---|---|
| O1 | threshold 0.5; a target with an area, apart from the root; two updates; then the same with a target without a box | the first update gives one entry, the second none (**red on main**). For the target with an area the entry has ratio 0 and `isIntersecting` false; for the one without a box the cell reads the number of entries only (§8.2) | the index starts at 0 |
| O2 | threshold 0; a target with an area, apart from the root; then it touches the edge of the root | an entry with ratio 0 and `isIntersecting` true (§3.2.10 step 11) (**red on main**) | only the index is compared |
| O3 | O2, then the target moves apart again | an entry with ratio 0 and `isIntersecting` false (**red on main**) | only a change to true is looked at |
| O4 | threshold 0; a target without an area, inside the root | the first entry has ratio 1 and `isIntersecting` true (§3.2.10 step 12) | (guard) |
| O5 | thresholds 0 and 0.5; the ratio goes from 0.1 to 0.2, then to 0.6 | nothing, then one entry | (guard) |

**PR 2**

| | Act | Expected | Mutant |
|---|---|---|---|
| R1 | a page with one frame in its thread | the page's list has one `Frame` with the element's id and nothing of the frame; the table has the frame's list; the scene equals the one built from the old nested list | the backend applies the offset twice; the builder asks for a list |
| R2 | a `Frame` with no entry | nothing drawn, no layer pushed | a layer is pushed without a pop |
| R3 | the frame and the page change in one turn | one message with both | the frame's list is sent in a message of its own |
| R4 | script removes the element | one message: a page list with no reference, and `Ended`; the tab's table is empty | `remove` does not record |
| R5 | the page navigates with two frames | both entries end before the new page's list is drawn | `take_all` does not record |
| R6 | the frame navigates | the message has `Ended` and then `Shows` for one id, in this order; the assertion is on the message, not on the table after it | `Ended` is recorded in `retire_iframe_connection` in place of `remove` |
| R7 | the content thread ends while the tab lives | the tab draws its last picture, page and frames | (guard) |
| R8 | two sends with no render between | the second sends nothing | an empty update is sent |
| R9 | a wheel scroll of the page | the page's list has the new offset; the frame's entry is the same `Arc` | the patch is not seen as a new list |
| R10 | inline mode, a page with an `<iframe>` | drawn; no panic | (guard) |
| R11 | the paged builder on a page with a connected `<iframe>`; a page drawn against a table | the reference is in the page list; the frame's list is drawn | the paged walk skips the arm |
| R12 | a table whose list refers to its own id | drawing ends | no depth limit |
| R13 | an `<iframe>` with `opacity: .5` | `PushOpacity`, `Frame`, `PopOpacity` | (guard) |
| R14 | script inserts an `<iframe srcdoc>` | its first list is in the message that has the reference | registration does not record `Shows` |
| R15 | a frame navigates and the answer gives no document | no `Ended`; the old list stays | `Ended` is recorded before the load |
| R16 | script removes the element and puts it back in one turn | `Ended` with the old id, `Shows` with the new one | `Ended` takes the id of the element if it has one |
| R17 | a frame thread whose animation has ended, while the page is idle | the thread tells the end of its wish once; the page waits for the poll interval again | the new value is sent only when it is true |

**PR 3** (`RENDER_PASSES` is one counter for a thread today; PR 3 counts for each pipeline and moves its three readers, `visibility_tests.rs`, `app_key_target_tests.rs` and `content_key_target_tests.rs`)

| | Act | Expected | Mutant |
|---|---|---|---|
| T1 | a timer in the frame changes the frame | page passes +0, frame +1; one message with `page` absent (**red on main**) | the page's decision reads `any_iframe_needs_render` |
| T2 | page and frame change in one turn | one message; the page updated first | frames before the page |
| T3 | two frames change; the second element is first in the tree | they update in tree order | the reverse of the tree order |
| T4 | a `ResizeObserver` inside the frame; the frame resizes its target | one callback (**red on main**) | a frame's update delivers intersections only |
| T5 | the page calls `observe()` in an `<iframe>`'s `load` listener and changes nothing; threshold 0.5, the target is out of view | the page updates; one callback, then page passes +0 for five turns | the target is no reason in `needs_update` |
| T6 | a `ResizeObserver` callback of a frame changes the size of its target every time | one frame update for each turn; `idle_wait_timeout` is above zero and at most the frame interval; with no other reason to wake, the next update comes after the interval | the wait is zero |
| T7 | a window message makes the frame draw on its canvas, same size | frame only; new pixels in its entry | `has_dirty_canvas` asked of the page only, by `render_changed` and by `needs_update` |
| T8 | the page draws on its canvas; the frame is idle | page only | (guard) |
| T9 | a control in the frame has the focus; page script sets `iframe.hidden = true`, so the page's focus fixup moves the focus | the message has a new list of the frame, without the focus ring | the second reconcile after the frames |
| T10 | R14 with a frame whose initial script focuses a control and disables it | the frame's first list is in the message that has the reference, and shows the focus fixup | `render_frames` reads only the flag |
| T11 | U4 of #1371's plan | the page is not rendered at all; the table shows the frame's new list | (guard) |
| T12 | a click, then a key, in a frame that has the page's focus already; both change the frame | page passes +0; messages with `page` absent (**red on main**) | a handler sets the page's flag after routing |
| T13 | an `IntersectionObserver` callback in the frame sets the value of an `<input>` there | the next turn updates the frame again and its list has the value | the flag is cleared after the update |
| T14 | a frame's `beforeunload` listener sets the value of an `<input>`; the answer of the load gives no document | the frame's next list has the value (**red on main**) | no baseline around `beforeunload` |
| T15 | a hidden page whose script calls `observe()` | page passes +0 for five turns | an unreported target is a reason without the visibility |
| T16 | a target that was reported out of view; the page is hidden; a change of style brings the target into view | no callback while the page is hidden (**red on main**; the thresholds include one that the change crosses) | the delivery does not ask for the visibility |
| T17 | T16 in a frame; then the page becomes visible and nothing else changes | one callback in the frame | the flag is not set when a document becomes visible |
| T18 | a click in a frame that moves the page's focus from a control to the `<iframe>` | page passes +1, and the page's list has no focus ring on the control | the routed click takes no baseline on the page |
| T19 | page script inserts an `<iframe>` with no `src`; its `load` listener, which runs in the rescan, adds an element to the page | after the update `listed_version` is below the document's version; a later message has a page list with the change | the version is written at the end of the update |
| T20 | a CSS animation runs in the frame and nothing else happens | the frame updates at each frame interval; page passes +0 (**red on main**) | only the `TurnRender` answer goes into the flag |
| T21 | a `versionchange` listener of the page sets the value of an `<input>` | the next list has the value (**red on main** if nothing else renders the page) | that arm takes no baseline |
| T22 | a navigation to a page with an `<iframe srcdoc>` | the first message of the new page has the frame's list | PR 3 drops the record at registration |
| T23 | an `IntersectionObserver` in a frame with its own thread, with its root in the frame | one callback | the thread's loop calls `render_after_tasks` in place of `update_frame` |
| T24 | a `hashchange` listener sets the value of an `<input>`; the page goes to a fragment | a later list has the value (**red on main** if nothing else renders the page) | `same_document_step` takes no baseline around it |
| W1 | a lazy frame below the page's visible part; the wheel scrolls to it | it loads in the same turn; page passes +0 (**red on main**) | the wheel runs only the observers |
| W2 | the page's `IntersectionObserver` with a target below the visible part; the wheel scrolls to it | one callback in the same turn; page passes +0 (**red on main**) | the wheel runs only the lazy check |
| W3 | the page is changed by `eval_script` and no turn runs; then the wheel moves the page away from offset 0 | the turn runs an update of the page, and the change is laid out | the build of the wheel writes the version |

**PR 4**

| | Act | Expected | Mutant |
|---|---|---|---|
| X1 | a page with a frame in its own thread | the table has its list (**red on main**) | `drain_frames` drops the list |
| X2 | that frame idle for 20 frame intervals | 0 pictures from the thread | the loop does not ask `needs_update` |
| X3 | a timer in that frame changes it | one message with `page` absent; page passes +0 | the drain asks for a page render |
| X4 | page script removes the element in the turn in which a list of the frame is in the channel | the message has `Ended` for the id and no `Shows` for it | `drain_frames` records without `is_current` |
| X5 | the thread navigates itself | the entry is replaced by the new document's first list | (guard) |
| X6 | a click in that frame changes it | a new list | the click arm does not set the flag |
| X7 | the frame's thread ends without being told to | its last list stays in the table; its wish for an animation frame is false, and the page waits for the poll interval | `drain_frames` does not look at the closed channel |
| X8 | T17 with a frame in its own thread | one callback in the frame | the visibility arm of the loop does not set the flag |

**PR 5**

| | Act | Expected | Mutant |
|---|---|---|---|
| I1 | a frame below the visible part of the page; its script observes an element, with no root | the first callback says `false`; after the page scrolls to it, one callback says `true` (**red after PR 3**) | the frame's viewport stays the root |
| I2 | a frame of which the page shows the upper half; a target that has the size of the box | the ratio is one half | the root is used for `isIntersecting` and does not cut the intersection rectangle |
| I3 | I1 with an observer whose root is an element of the frame | the first callback says `true`; the page's scroll calls nothing | the new input is used for every observer |
| I4 | the page is scrolled; then a visible frame of the same origin and the page each start an observer with no root | both first entries have the same `rootBounds` | `rootBounds` is taken in the frame's coordinates |
| I5 | the page scrolls; the frame has no such observer | the frame's `RENDER_PASSES` +0 | the reason ignores the targets |
| I6 | I1 with a frame in its own thread | the same `isIntersecting` | the value is sent only to frames in the page's thread |
| I7 | a frame with a box of 300 x 150, all of it visible; a target at x = 400 | the ratio is 0 | the clip is the viewport that the frame is laid out for |
| I8 | a frame of the same origin 50 px below the visible part; `rootMargin: 100px`; a target 20 px high at its top | `isIntersecting` true, ratio 1 | the clips are cut by the root before `rootMargin` |
| I9 | I8 with a frame of another origin: once in its own thread, once a `srcdoc` frame with `sandbox="allow-scripts"` in the page's thread | `isIntersecting` false, `rootBounds` null | the root rectangle is sent to every frame; or to every frame in the page's thread |
| I10 | a frame thread that has no `RootView` yet, with an unreported target | no callback, and no update of its own | the target is a reason without the value |
| I11 | a frame in a page element with `overflow: hidden` that shows its upper half | the ratio is one half | only the content box of the `<iframe>` clips |

**Can the mutants be told apart?** R4 and R5 each have their own exit. The mutant of R4 also fails R6 and R16, which need the record too; their own mutants leave R4 green. The mutant of O2 fails O3 as well; that of O3 leaves O2 green. T1 fails on the page's count. The mutant of T2 fails T2, T9 and T10; the mutant of T9 fails only T9. The mutant of T10 leaves out the first update of every frame, so it also fails the cells that wait for a first observer callback in a new frame (T4, T6, T13, T17). R14 is a cell of PR 2; from PR 3 on an inserted frame also updates in the same turn, so a missing record shows only for a new page (T22), and T10 looks at what only an update does, the focus fixup. T19 reads `listed_version` itself, because the flag raised by the listener would paint the change also with the version written late. In T16 and T17 the target was reported before the page is hidden, so the reason "not reported yet" does not hide the mutant. T16 is a page and T17 a frame, and T17 looks only at the callback after the change to visible. X1's mutant also fails X3, X5 and X6; X2's mutant leaves them green. The mutant of I1 fails the other cells of an observer with no root as well; each of their mutants leaves I1 green. The mutant of I6 fails the half of I9 that runs in its own thread as well.

**Timing** (release, the check of #1371 off, medians, the same machine, main and branch built one after the other; limit 1.05 against main for every row that is not expected to drop). `frame_render_timing` of #1371 gets the rows.

| PR | Row | Expected |
|---|---|---|
| 2 | a page of 2,000 blocks with 0, 1 and 5 frames of 2,000 blocks: one page render with its send; one scene build | ≤ 1.05; the send is expected to drop |
| 3 | the same pages: a turn in which one frame changed | the page's part is 0; #1371 measured the list alone at 23.8 ms of 93.0 for the page |
| 3 | the same pages: a turn in which the page changed; a page with 1,000 observer targets and no change (the new reason) | ≤ 1.05 |
| 3 | a page of 2,000 blocks with 0 and with 1,000 observer targets: one wheel scroll. Main asks no observer there | ≤ 1.05 with 0 targets; with 1,000 the time of one delivery is added, and it stays below that of a page update |
| 4 | a page of 2,000 blocks with one idle frame thread: page turns, messages and tab repaints in one second | no more than main |
| 4 | one list arrives from a thread: the turn | ≤ 1.05 of main's turn, which only stores the list |
| 5 | a page of 2,000 blocks with 5 frames of 2,000 blocks and no observer: one scroll of the page | ≤ 1.05 |

If a row is over its limit, the PR stops and the number comes back to the driver before anything is narrowed.
