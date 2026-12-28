# The prompt of `beforeunload`

- Lane: DOM/form (L3). This is the plan of PR 3 of `docs/plans/2026-12-unload-at-commit.md` (the umbrella). It is three PRs: 3a → 3b → 3c (§9). Edges to other programs: the document-turn PR (`docs/plans/2026-12-document-turn-and-network-receiver.md` on its branch) → 3b, because both change `content/event_loop.rs` and the loop of `content/iframe/thread.rs`. 3a has no edge to it: both change `create_sibling_handle` of elidex-net, and either can land first (§4). 3c and the plan of `#11-frame-cannot-navigate-itself` have no order but share one value (§6).
- Base for code cites: `2780cabe5`. Everything here was read, not run. For 3b, §5 and its cells were read again at `18574113b`. Shell paths without a prefix are under `crates/shell/elidex-shell/src/`.
- Closes the parts (b) and (c) of `#11-beforeunload-event-object-and-prompt`: `returnValue` is read, and the prompt with all of its conditions. Part (a), the event object, is on main.
- "The spec" is HTML. *Steps to fire beforeunload*, *checking if unloading is canceled* and "step 6" are §7.4.2.4 Preventing navigation. *Apply* is *apply the history step*, §7.4.6.1.

## §0. What this decides

1. **A document says only that a prompt is wanted.** `fire_beforeunload` returns whether the conditions 2, 3 and 4 of step 6 hold at that document. The caller of the check asks the user once, after every document has answered, if any of them wants it. A frame thread whose document wants it stands still until the check is over. So there is at most one prompt for each check without a flag that threads would share. Basis: step 6, first condition; CLAUDE.md, "Concurrency by ownership and phases". What differs from the literal order is in §8, 1 to 3.
2. **The content thread waits for the answer in HTML's *pause*.** It blocks on an answer channel of its own, as `ask_frames_to_unload` does. No message is handled meanwhile; they stay in the queue. A closed answer channel means "continue". The browser thread never waits for a content thread that may be waiting for it (§5.4).
3. **Closing a tab is a request (3a).** The browser thread sends it and goes on. The tab goes away when its thread has ended. In 3b the user can refuse. The end of the application stays a forced end: unload, no prompt.
4. **A window with several tabs is closed tab by tab.** Each tab is asked on its own, those that continue close, and a tab whose user stays keeps the window open. Basis: *definitely close* is defined for one top-level traversable and returns for that one alone (§7.3.1.6, step 2).
5. **App mode gets no prompt; its result stays "continue".** Only tests can construct it (§7). A prompt there would be code that no user can reach. §7 also has the design for the case that it is wanted.
6. **Sticky activation is a component of its own** on the Window entity, so consumption cannot remove it (3b). A commit carries it over by the four conditions of *apply* step 14.12.2 (3c).
7. **A listener's string is compared with the empty string and then dropped.** It never leaves the content thread, so it cannot be shown. Basis: step 6.4.1, the message "is not customizable".
8. **On a refusal nothing is changed, because nothing was changed yet.** The ask is before the fetch, the history and the unload at every caller. Two things are not undone by that alone: the typed text of the address bar, and the attributes of a frame's element that would ask again (§5.6).
9. **Step 6's last condition** ("unlikely to be annoying, deceptive, or pointless") is false in one case: the URL of a top-level navigation has a scheme that makes no document (`mailto:`), so the page would not be unloaded whatever the user says. A frame gets an error document for such a URL, so its document would be unloaded, and the condition is true. The event is fired as today. It is true everywhere else, also for a tab in the background and right after a refusal (§5.5).

## §1. The order in the spec, and what elidex does

| Spec | Order | elidex today | Missing |
|---|---|---|---|
| *steps to fire beforeunload* | 2, 3 counters +1; 4 the event; 5 nesting −1; 6 the conditions, then 6.4.1 ask and *pause*, 6.4.2 not confirmed: canceled; 7 counter −1 | `fire_beforeunload` (`pipeline/document_end.rs`) does 2, 4, 7 | 6 |
| *checking if unloading is canceled* | 7 a task for each document, none left out; 8 wait for all; 9 the result | `ask_to_unload` and `ask_documents_to_unload` (`content/iframe/lifecycle.rs`), without a result | the result |
| *navigate*, §7.4.2.2 | 21 set the ongoing navigation; 25.1 check; 25.2 not "continue": abort these steps | `handle_navigate` (`content/navigation.rs`): `begin`, then the ask | 25.2, first half |
| *apply*, §7.4.6.1 | 5 check, and return its result if it is not "continue"; 8.4 set the ongoing navigation; 14.12.2 carry sticky activation over | `handle_navigate` with `Commit` / `Keep`: the ask, then `begin` | the return of 5; 14.12.2 |
| *definitely close*, §7.3.1.6 | 2 check over all inclusive descendants, not "continue": return; 3 unload and destroy | the `Shutdown` arm (`content/message_dispatch.rs`) | the return of 2 |
| *activation notification*, §6.4.2 | 5.1 the timestamp; 5.3 sticky activation | `EcsDom::notify_user_activation` does 5.1 | 5.3 |
| *pause*, §8.1.7.3 | 3 update the rendering if necessary; 4 no further task | the frames' answers are waited for like this, without 3 | 3, before the prompt |

**Closing a tab today.** `TabManager::close_tab` (`app/tab.rs`) sends `Shutdown` and joins the thread on the browser thread, so the browser thread waits for the content thread. If the content thread asked the browser thread for a prompt there, both would wait for ever. A close of the window ends the event loop, and `Drop for App` joins the threads one after the other.

## §2. Coupled invariants

- **I-1 One prompt.** One check shows at most one prompt, and only after every document has answered.
- **I-2 All conditions.** A prompt is shown only if step 6 holds at a document of the check.
- **I-3 No wait in a circle.** The browser thread never blocks on a content thread that can be waiting for an answer.
- **I-4 A refusal changes nothing.** Document, script state, history, cursor and URL shown are as before the attempt. What *navigate* does before its check stays done: an older navigation is over (step 21), and a lazy frame does not wait any more (step 12).
- **I-5 A close can always be completed** by the user, whatever the page or its thread does.
- **I-6 Sticky activation** never goes from true to false within a document, and reaches a new document only by *apply* step 14.12.2.
- **I-7 No page text** in the prompt.
- **I-8 Nothing else while a frame thread is held.** From the last answer of the documents until the held frame threads go on, the page's thread calls nothing that runs script or can wait for a frame thread.

| Pair | Where they meet | Rule |
|---|---|---|
| I-1 × I-2 | several documents want a prompt | any one is enough; the prompt does not say which |
| I-1 × I-3 | a frame thread wants one | it answers its page's thread and waits for the end of the check; the page's thread waits for the browser. One chain, frame → page → browser, and the browser waits for nobody |
| I-1 × I-4 | a second check while a prompt is open | cannot start: the thread that would start it is paused |
| I-1 × I-5 | a close while the prompt of a navigation is open | the browser answers that prompt with Stay, and the close has a check of its own; this ends when the close is refused (§5.4) |
| I-1 × I-6 | two documents, one activated | each reads its own Window |
| I-1 × I-7 | two documents set `returnValue` | neither string is kept |
| I-1 × I-8 | several frame threads are held | one drop at the end of the check lets all of them go on |
| I-2 × I-3 | no frame is presented (window covered) | the thread waits, the browser does not |
| I-2 × I-4 | a page asks again right after a refusal | asked again (§5.5) |
| I-2 × I-5 | the forced end of the application | the event, no prompt |
| I-2 × I-6 | the activation was consumed by a pop-up | still true; hence a component of its own |
| I-2 × I-7 | `returnValue` set, event not canceled | wanted; only "is empty" is read |
| I-2 × I-8 | an in-process frame's listener runs while a frame thread is held already | it runs before the last answer is read, and script waits for no frame thread: it can only send to one |
| I-3 × I-4 | the browser's end goes away during the prompt | "continue": nobody is left who could refuse |
| I-3 × I-5 | the application ends while a prompt is open | the open prompts are answered before the join |
| I-3 × I-6 | a frame thread's activation is needed by its page's thread | it comes with the answer to the ask (3c); no second round |
| I-3 × I-7 | — | no meeting point |
| I-3 × I-8 | the render before the prompt | `paint` only (§5.4). The turn's full render can ask or join a frame thread, and that one may be held |
| I-4 × I-5 | a refused close | the tab is not closing any more; the next click is a new request |
| I-4 × I-6 | a refusal | sticky activation stays; the click that opened the link is consumed or not as today |
| I-4 × I-7 | the address bar after a refusal | the URL of the browser's own record, not the text of the page |
| I-4 × I-8 | a listener changed the `src` of a frame, or removed it | nothing is done about it before the answer. The next turn does it, with a check of its own for the `src` |
| I-5 × I-6, I-5 × I-7 | — | no meeting point |
| I-5 × I-8 | the answer to a close is `Leave` | the held threads go on first; `unload_frames` joins them after that |
| I-6 × I-7 | — | no meeting point |
| I-6 × I-8 | the activation of a held thread is needed | it came with the answer (3c) |
| I-7 × I-8 | — | no meeting point |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 6 (i) | a prompt was already shown | by construction, §5.3 | ✓ | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 6 (ii) | sandboxed modals flag | `fire_beforeunload`, `modals_allowed` | ✓ | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 6 (iii) | sticky activation | `fire_beforeunload`, `has_sticky_activation` (NEW) | ✓ | yes |
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 6 (iv) | canceled, or `returnValue` not empty | `fire_beforeunload` | ✓ | yes |
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 6 (v) | annoying, deceptive, pointless | `may_unload` (NEW): no document can result | ✓ | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 6.2, 6.3, 6.5 | WebDriver BiDi | none | ✗ (elidex has no BiDi) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 6.4.1, 6.4.2 | ask, pause; not confirmed | `may_unload`, the prompt in the chrome | ✓ | yes |
| WHATWG HTML §7.4.2.4 Preventing navigation | fire 7 | the counter after the pause | `fire_while_unloading` ends before it | ✗ (§8, 2) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | check 7, 8, 9 | all documents, then the result | `ask_to_unload`, `ask_frames_to_unload` | ✓ | no |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 25.2 | refused | `handle_navigate`; `try_load_iframe_entity` | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 3, 5, 6.3 | the initiator's origin | a parameter of `handle_navigate`, 3c | ✓ | yes |
| WHATWG HTML §7.4.3 Reloading and traversing | reload, traverse | refused | `handle_navigate` with `Keep` / `Commit` | ✓ | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | apply 5 | refused: before 8.4 | the same | ✓ | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | apply 14.12.2 | the four conditions | `carries_sticky_activation` (NEW), 3c | ✓ | yes |
| WHATWG HTML §7.4.6.2 Updating the document | step 6 | set before scripts may run | `run_initial_scripts`, 3c | ✓ | no |
| WHATWG HTML §7.4.1.2 Document state | the items | initiator origin; was created via cross-origin redirects | `HistoryEntry`, 3c | ✓ | no |
| WHATWG HTML §7.5.1 Shared document creation infrastructure | create 13 | redirect taint not "same-origin" | `receive_document`, 3c | ✓ | yes |
| WHATWG Fetch §2.2.5 Requests | redirect-taint 4.2, 4.3 | a hop to another origin | `has_redirect_taint` (NEW, elidex-net), called by `receive_document`, 3c | ✗ (same-site and cross-site are one result) | yes |
| WHATWG HTML §7.3.1.6 Navigable destruction | definitely close 1 to 3 | refused; continue | `Shutdown` (3a), `Close` (NEW) (3b) | ✓ | yes |
| WHATWG HTML §7.2.7.7 The BeforeUnloadEvent interface | `returnValue` | the string after the dispatch | `sync_flags_from_event`, 3b | ✓ | yes |
| WHATWG HTML §6.4.1 Data model | sticky activation | true from the first notification on | `StickyActivation` (NEW) | ✓ | yes |
| WHATWG HTML §6.4.2 Processing model | notification 5.3 | set | `EcsDom::notify_user_activation` | ✓ | yes |
| WHATWG HTML §6.4.2 Processing model | consume 5 | only the timestamp | `EcsDom::consume_user_activation` (unchanged) | ✓ | no |
| WHATWG HTML §7.1.5 Sandboxing | active sandboxing flag set | modals | `HostDriver::sandbox_flags` | ✓ | no |
| WHATWG HTML §8.1.7.3 Processing model | pause 3, 4 | render, then no task | `ask_user` (NEW), `ContentState::paint` (NEW) | ✗ (3 in part, §8, 4) | no |

**Breadth**: K=2, M=25. M≥20: a split is recommended; the program is three PRs (§9).

### §3.1 User-input touch audit

- `returnValue` is a page's string. The VM converts it as today; the shell tests it for emptiness and drops it. It is in no message, log or label.
- The user's click or key on the prompt goes to egui in the browser thread. The page gets no event for it, and it does not activate a Window.
- While a prompt is open, no input that starts something (press, key down, wheel, move) is sent to that tab. What ends something (release, key up, pointer left) is queued (§5.5). A click on a control of the chrome that sends a message (`Back`, `Navigate`) is queued.
- Redirect URLs are read for their origins only.

## §4. PR 3a: a close is a request

No new message. `Shutdown` stays the message; what changes is who waits.

**The browser's side.** `Tab` gets `closing: Option<Instant>`, the time of the request. A new file `app/tab_close.rs` (NEW) has the whole life of a close, and `TabManager::close_tab` goes away:

| State of the tab | The user closes it | After |
|---|---|---|
| running | `request_close` (NEW): send `Shutdown`, `closing = Some(now)` | the tab stays in the bar with its title dimmed; its page stays visible |
| closing, less than `CLOSE_GRACE` (NEW, 5 s) ago | nothing | as before |
| closing, `CLOSE_GRACE` or longer ago | the forced removal: drop the channel and the thread's handle without a join; remove the tab | the thread ends by itself when it can, or with the process |
| its thread has ended (`connected == false`) | join, remove, at once | — |

`remove_ended` (NEW) joins and removes every closing tab that is not connected. It runs at the end of `drain_content_messages`, so the messages that the last `unload` queued are read first. No "closed" message is needed: the content thread's endpoint wakes the browser once when it is dropped (`WakeOnClose`, `crates/core/elidex-plugin/src/channel.rs`), and the drain then sees `Disconnected`. The join after that waits only for the rest of the thread's locals; the frame threads were joined in `unload_frames`. If the drain of a closing tab stops at `MAX_DRAIN_PER_TAB`, another pump follows, because every send of the content thread queues a wake of its own. A tab whose thread ended by a panic is not closing and stays, as today.

**Why a time.** A second click right after the first must not skip the answer of the page: in 3b it would skip the prompt. A tab whose thread does not return to its loop must still be closable. The spec leaves both open: "User agents may destroy a top-level traversable at any time" (§7.3.1.6).

**What a thread that was left behind still holds.** Its script runs on until it returns to the loop, or until the process ends. In the loop it finds the message of `request_close`, which is still in its queue, and runs `unload` then. So the `unload` of such a tab comes late or never. Nothing else waits for the thread:

- *Messages*: the browser's end is dropped, so what the thread sends is lost. When its endpoint is dropped, the browser gets one more wake, and that pump finds nothing.
- *Network*: a handle of elidex-net belongs to a family. `create_renderer_handle` starts a family, and `create_sibling_handle` gives the new handle the family of the old one. So the workers of the tab are in the family of the handle that the tab's thread got, and with the document-turn PR every document of it too. `Tab` keeps the `NetworkFamily` (NEW), and the forced removal calls `NetworkProcessHandle::end_family` (NEW). For every client of the family the broker does what `UnregisterRenderer` does today: it cancels the requests, closes the sockets, and a thread that waits for a fetch comes back. It also remembers that the family has ended, because the thread may still run and make a sibling. The broker does not register that one: it drops the acknowledgement, and `register_with_ack` then returns a handle that is unregistered from the start, as it does for a broker that is gone. Both are control messages, which the broker takes one after the other, so their order does not matter. Not in the family: a service worker, which is not the tab's, and a `credentialless` frame, which has a network process of its own. The broker keeps one number for each family that was ended by force, until the process ends.
- *What goes on*: a dedicated worker runs on a thread of its own, and the page's thread stops it when the document ends. Until then its script runs, without network. The network of a `credentialless` frame goes on for as long.
- *Storage*: `WebStorageManager` is one object that all tabs share, and it keeps the list of what is not on disk. The forced removal calls `flush_dirty` once, since the last tab may be the one that is left behind.
- *Service workers*: the browser answers a request on the tab's own channel, which is gone; nothing of it is kept elsewhere.

**The next tab.** When the active tab is removed, its neighbour becomes active, as today, and is told that it is visible. On main it is not: `close_tab` only sets `active_id`, and a tab that was hidden by a switch stays hidden after its neighbour closes. The two sends of the `SwitchTab` arm (`app/threaded.rs`) move into `App::activate_tab` (NEW), which both use.

**The window.** `CloseRequested` calls `App::close_window` (NEW): `request_close` for every tab by the table above. A tab that a page opens meanwhile is a tab like others and keeps the window. In app mode the arm calls `close_documents` and ends the loop, as today.

**Who ends the event loop.** One check at one place. `App::is_finished` (NEW) is true in threaded mode when the first tab was made (`pending_initial_spawn` is empty) and no tab is left. `about_to_wait` (`app/mod.rs`) ends the loop then. winit calls it after every batch of events, before it waits, so it sees each removal: the one in a pump, and the two that happen at once in `request_close`. Nothing else ends the loop for a missing tab. The parameter `&ActiveEventLoop` of the functions in `app/threaded.rs` has no other use than the exit in the `CloseTab` arm, so it goes away, and a test can call them.

**The end of the application.** `Drop for App` keeps `shutdown_all`: `Shutdown` to each tab, then join. It has tabs only if the loop ended for another reason than the last close. `Tab::shutdown` drops its channel before the join from 3b on (§5.4).

## §5. PR 3b: the prompt

### §5.1 What a document answers

`fire_beforeunload` returns `bool`: a prompt is wanted. After the dispatch it is the conjunction of

- `elidex_plugin::sandbox::modals_allowed(self.runtime.sandbox_flags())`,
- `has_sticky_activation` of its Window,
- `event.flags.default_prevented`, or the `returnValue` of the payload is not empty.

A destroyed document answers false. `ask_to_unload` returns its own document's answer together with the `FramesAsked` that the closure for the frames returns (§5.3), not a `bool` made of both: a closure that reduced it to a `bool` would drop it, and the held frame threads would go on before the prompt. `may_unload` keeps the value until the answer. Both are `#[must_use]`. The event is fired in every document first; no answer ends the round early (step 7: every document gets its task).

### §5.2 `returnValue` (the piece for the VM lane)

This is the only change in `crates/script/elidex-js`, one commit of its own.

- `EventPayload::BeforeUnload` (`crates/core/elidex-plugin/src/event_types.rs`) becomes `BeforeUnload { return_value: String }`. It is made with the empty string, the initial value of the attribute (§7.2.7.7). `crates/script/elidex-js/src/engine/tests_handler_return.rs` makes the payload at two places, which follow.
- `create_event_object` (`crates/script/elidex-js/src/vm/host/events.rs`) matches the new shape. The event starts with the empty string as today; it does not read the payload.
- The writer is `sync_flags_from_event` (`crates/script/elidex-js/src/vm/host/event_target_dispatch.rs`), which `leave_ua_listener` calls after each listener of a dispatch by the user agent, and after its microtasks. It already copies `default_prevented` from the event object to the `DispatchEvent`. For the interface `BeforeUnload` it also copies the string to the payload. A string with a lone surrogate is converted with replacement, so a string that is not empty stays not empty.
- The reader is `fire_beforeunload`, in the same PR. The event object is dead after the dispatch, so the payload is the only way out, and it is the event's own data: no second channel between the VM and the shell.
- `sync_flags_from_event` writes the string only if the `DispatchEvent` has this payload. It looks at the payload first and touches no string otherwise, so a listener of any other event costs what it costs today. A script's own `dispatchEvent` runs on a local `DispatchEvent` with `EventPayload::None`, so nothing is written there.
- Each listener writes the current string, so the last value counts: a string that a later listener sets back to empty is empty (cell C7d).

### §5.3 The caller asks

`ContentState::may_unload(&mut self, scope, purpose) -> bool` in `content/unload_prompt.rs` (NEW) is the check of §7.4.2.4 for the content thread. `scope` is "with frames" or "top document alone"; `purpose` is a navigation, a close or the forced end, and for a navigation whether a document can result. It runs `ask_to_unload`; if a prompt is wanted and the last condition holds, it asks the browser and returns the answer. Its callers are the ask in `handle_navigate`, the `Close` arm and the `Shutdown` arm. `try_load_iframe_entity` asks its one frame with `ask_frames_to_unload` and uses the same second half, `ContentState::ask_user` (NEW).

`ask_frames_to_unload` returns `FramesAsked` (NEW): whether a frame wants a prompt, and the ends that hold the threads which do. `BrowserToIframe::BeforeUnload` carries a `Sender<FrameAnswer>`. All threads are sent to first and run in parallel, the in-process frames run next, then the answers are read: the order of today. A thread that ends without an answer wants nothing. An in-process frame whose event ran is marked `needs_render`, since its document may stay and its listener may have changed it.

**A frame thread that goes on** renders during the prompt and sends its list at each frame. The prompt has no time limit and the page's thread does not read, so the lists would pile up. Before the wait `ask_user` therefore sends `ParentWaits(Receiver<Infallible>)` (NEW) to every frame thread, also to those that the check does not ask, and keeps the sending end until the answer. A thread sends no list while that end lives; its other messages go on. The first frame after it sends the current list, so no change is lost. A thread that stands still reads the message when it goes on, and the end is gone by then. Without a prompt nothing changes: a list at each frame, read or not.

**A frame thread that wants a prompt stands still.** By step 6.4 the event loop of the document that asks is paused. `FrameAnswer` (NEW) is `Continue` or `WantsPrompt(Sender<Infallible>)`. The thread makes a channel, gives its sending end away with the answer, and blocks on the receiving end. Nothing is ever sent on it: the page's thread drops `FramesAsked` when the check is over, and the failed `recv` lets the thread go on. So no path can forget it: an early return, a panic and the end of the page's thread drop it too. The frame's messages stay in its queue meanwhile. After the answer it runs again, whichever it was: after `Leave` its document lives until the commit, as every document does during the fetch (*navigate* 25.9), and then gets `Unload`. The release comes before that, because `may_unload` has returned by then, so `unload_entries` never waits for a thread that stands still. If several frames want a prompt, all of them stand still, also those that the spec would let go on after the first prompt was shown; none of them can navigate or open a window by a timer while the user decides. While `FramesAsked` lives, I-8 holds: between the last answer and the drop there are only `paint`, the send of the prompt and the wait for its answer. `try_load_iframe_entity` drops it before `load_iframe`, which can run scripts, and before `unload_entries`, which joins. The frame thread's own `handle_navigate` (`content/iframe/thread.rs`) has no sender in production (`#11-oop-iframe-navigate-completeness`); it continues, whatever the answer.

### §5.4 The wait

`ask_user` paints and sends the display list. Then it sends `ContentToBrowser::UnloadPrompt { purpose, answer }` (NEW), where `answer` is a `Sender<UnloadAnswer>` (NEW: `Leave`, `Stay`) of a one-place channel, and blocks on the other end.

**The paint** is *pause* step 3: the page may stay on screen for minutes. The turn's render, `ContentState::re_render` (`content/mod.rs`), cannot be called there. It also runs script and handles frames, and a frame thread that it asks or joins may be a held one (I-8). So the part that only paints becomes a function of its own:

| Part of the render today | Runs script | Waits for a frame thread | After the split |
|---|---|---|---|
| canvas drawing (its drain runs queued tasks), focus of the frames, render of the in-process frames | yes | no | `ContentState::re_render`, before the paint |
| a scroll that script asked for | no | no | the same place |
| `pipeline.scroll_offset` and `caret_visible` take the values of `ContentState` | no | no | `ContentState::paint` (NEW), at its start: the one place where they are copied, for the turn's render and for the prompt |
| `crate::re_render` (`lib.rs`): mutation records, custom elements, `prune_unused_keyframes`, focus fixup | yes | no | `crate::settle_before_paint` (NEW) |
| `crate::re_render`: style, layout, display list, and in tests the full pass that checks a kept layout | no | no | `crate::paint` (NEW) |
| the clamp of the scroll offset to the new layout | no | no | `ContentState::paint`, after `crate::paint` |
| the version for `last_render_dom_version`, `focusable_cache` | no | no | `ContentState::re_render`, after the paint |
| resize and intersection observers, focus of the frames again | yes | no | `ContentState::re_render`, after the paint |
| `rescan_iframes_by_diff`, `check_lazy_iframes` | yes | yes | the same |

`crate::re_render` stays, for app mode and its other callers, as `settle_before_paint` and then `paint`. `ContentState::re_render` calls the first of them and then `ContentState::paint`, which calls `crate::paint`; it does not call `crate::re_render`, which would paint twice. `ask_user` calls `ContentState::paint`, then `send_picture`. So there is one way to paint. `paint` does not write `last_render_dom_version`, and `ask_user` sets a mark, `ContentState::render_owed` (NEW). `ContentState::re_render` clears it before anything else, so a mark that is set during it stays: the ask for a frame runs inside its rescan. Step 5 of `pump_turn_within` reads the mark and then renders in full, also if the DOM did not change (a listener that only moved the focus), and then handles what the listener did to canvases, scroll, focus and frames. `idle_wait_timeout` reads it too: while the page is visible, the wait ends at the next frame. `send_picture` also sends the changes of the frames that the registry has recorded, so a frame that ended before the ask is gone from the picture together with its place in the list. What the user does not see during the prompt is in §8, 4.

| What arrives during the wait | What happens |
|---|---|
| nothing | the page is paused: no timer, no frame, no network turn. This is step 4 of *pause* |
| `Navigate`, `Reload`, `GoBack` from the chrome | queued. After the answer it runs with a check of its own: on the new document after `Leave`, on the old one after `Stay` |
| `SetViewport`, `SetDeviceFacts` | queued. After `Leave` the new document reads the `ViewportCell`, and the sequence guard drops the stale message; after `Stay` it is applied |
| `VisibilityChanged`, storage and service-worker messages | queued, as during any long task |
| `Close` | queued; the browser answers the open prompt of a navigation with `Stay` (below) |
| `Shutdown` | the browser answers the prompt itself (below) |
| the browser's end closes | the prompt's sender is dropped with the tab, or with the unread message: `recv` fails, "continue". The loop then ends by the closed channel |

**`Close` (NEW) and `Shutdown`.** `BrowserToContent::Close` is the user's close, which `request_close` sends from 3b on in the place of `Shutdown`: check with a prompt; continue: unload as today, the loop ends; refused: nothing, the loop goes on. `Shutdown` is the forced end: the same without the prompt. They share one arm with `purpose`. If the browser's end is gone, `ask_user` cannot send, which means "continue". Both keep the priority that `Shutdown` has: the scan of step 1 and step 2 of `pump_turn_within`, and `dispatch_or_buffer_reentrant`, which handles it at once during the service-worker wait. What is new there: after a refused `Close` the turn goes on without a message, and the wait goes on. `is_destroyed` already tells the two outcomes apart. A `Close` is not put into the buffer of `dispatch_or_buffer_reentrant`: the user's close would wait for the navigation. So its listener can run in the middle of a navigation (§8, 14).

**A page cannot trap the user.** A page that navigates again after each refusal gets a new prompt each time, and each turn of the loop takes only one message, so a queued `Close` could wait behind several prompts. So from the user's close on, the browser answers every navigation prompt of that tab with `Stay` itself and does not show it, also the one that is open at that moment. The next prompt that the user sees is that of the close, where `Leave` ends the tab. Nothing is lost by it: `Stay` keeps the page, and the close is the user's later wish. The rule ends with the close: when the user answers the prompt of the close with `Stay`, `closing` is `None` again and the next prompt of a navigation is shown.

**The end of the application.** `Tab::shutdown` sends `Shutdown`, answers an open prompt with `Stay`, drops its channel, then joins. With `Stay` the navigation is over without a request; the thread then takes its queue in order until the `Shutdown`. A prompt that the browser has not read yet is dropped with the channel. `recv` fails there, so the navigation continues with its fetch, and the `Shutdown` is taken after it. The join waits for that work, as for any other task that runs.

**With the service-worker wait** (umbrella §6). A navigation N1 waits for the service worker and N2 arrives. N2 is asked about. If N2 is `Push` or `Replace` and is refused, N1 is over: *navigate* step 21 came before the check. If N2 is a reload or a traversal, the check is step 5 and the ongoing navigation is set in 8.4, so after a refusal N1 goes on. `handle_navigate` already has both orders; the refusal makes them observable (cells C9, C10). The time of the prompt counts against N1's 30 seconds; N1 then takes the plain fetch, which is what the deadline does today.

### §5.5 The prompt in the chrome

- **Where.** `Tab.unload_prompt` (NEW) holds the open prompt. It is drawn by egui after the tab bar and the address bar (`handle_redraw_with_tabs`, `app/render.rs`), only when its tab is active, as an `egui::Area` on the page's area that touches the chrome. The page is drawn below it and cannot draw over it. Not an `egui::Modal`: that blocks the tab bar and the address bar, and *pause* says that the user agent "should remain responsive to user input". The drawing and the answer are in `app/unload_prompt.rs` (NEW).
- **Text.** "Leave this page? Changes that you made may not be saved." Two buttons: Stay, Leave. A constant; no part of it comes from the page.
- **Keys.** Escape is Stay. Enter is Stay if no control of the chrome has the focus. The prompt does not take the focus. `forward_to_egui` consumes keys while an egui control has it, so a shortcut of the browser is taken before egui sees the key, and it does nothing else. In the address bar, Alt with an arrow is left to the text. The prompt takes only a key that went down while the user could see it. The first pass of an `egui::Area` only measures it and draws nothing (`Ui::is_visible` is false). The keys of the input of that pass and of the pass that draws the prompt first are ignored, and a repeated key-down (`repeat` of egui's key event) never counts. Otherwise the Enter that submits a form would also answer the prompt that the form's navigation opens.
- **Tab key.** While nothing has the focus, the first Tab goes to Stay, the next one to Leave, then the order of the chrome follows. egui alone would give the first Tab to the first control that is drawn, which is in the tab bar. So, before the chrome is built, if a prompt is open, nothing has the focus and Tab was pressed, `Memory::move_focus(FocusDirection::None)` ends egui's own search, and the prompt calls `request_focus` on Stay. From there the order of egui is right: the two buttons are drawn last and next to each other. In the passes whose keys are ignored the buttons are disabled.
- **Each prompt has ids of its own** for its area and its buttons. egui gives a release to the control of the press if a control with that id is there. So a press on Leave of one prompt, whose release comes on the next one at the same place, must find another id, in another tab and in the same one.
- **One pass, one tab.** What the user did in one pass of the chrome is for the tab that was drawn: first the answer, then the actions of the chrome, and then the tab with the next prompt of a close becomes active.
- **Input for the page.** `App::send_input` (NEW) is the one function by which `app/threaded.rs` sends input to a page. While the active tab has an open prompt it drops what starts something: `MouseClick`, `KeyDown`, `MouseWheel`, `MouseMove`. What ends something is sent and waits in the queue: `MouseRelease`, `KeyUp`, `CursorLeft`. A click is sent at the press, so the press opens the prompt and the release comes while it is open. Without the release the link would stay `:active` after Stay, and without `CursorLeft` it would stay `:hover`. `MouseRelease` is sent also if egui has consumed the event, because the pointer may be over the prompt by then; a page without a press ignores it. `cursor_in_content` changes only when the message is sent. If a key answers the prompt, the page can get the `keyup` of that key; a release has no other effect there.
- **Background tab.** The prompt waits in its tab until the user goes there. A page in the background that navigates itself does not take the screen. Not showing it at all would mean "continue" and lose what the user typed; that is the loss the prompt exists for, so the condition "pointless" does not apply. When the user closes a tab whose close prompt is open, that tab becomes active and nothing else happens; `CLOSE_GRACE` does not run while a prompt is open and starts again at the answer. When the user closes a background tab, or the window, the tab with the prompt becomes active; with several, the next one follows when one is answered.
- **Again after a refusal.** Asked again. By step 6 "no prompt" is "continue", which would turn the user's Stay into Leave.
- **Accessibility.** The chrome is not exposed to assistive technology today: in threaded mode no tree is sent to the platform adapter, and what egui produces for it is not forwarded (`app/render.rs`). The prompt is no worse and no better than the address bar. When the chrome gets its tree, the prompt must be a dialog with a name and take the focus.

### §5.6 Each way a document ends, and what a refusal leaves

The rows are those of the umbrella's §1.1 for which `beforeunload` is fired.

| Way | Who asks, over which documents | After Stay |
|---|---|---|
| address bar | the tab's thread; all | `begin` has run, as in the spec. The text of the address bar goes back to the URL shown: `ChromeState` keeps the last URL of `set_url`, and the browser restores it when it gives this answer. Not if the user is typing |
| link; form GET; form POST; `location.href`, `assign`, `replace` | the tab's thread; all | nothing to undo: no entry, no fetch, no POST. The `submit` event has fired and stays fired. `take_pending_navigation` emptied the slot, so it does not come back in the next turn |
| `location.reload()`, `history.go(0)`, reload button | the tab's thread; the top document | nothing to undo. The offset that `capture_scroll_on_leave` wrote is the current one of the current entry |
| `history.back()`, `go(n)`, back and forward buttons, to a new document | the tab's thread; the top document | the cursor has not moved (peek, then commit). `apply_traversal` returns false, so the synchronous updates behind it in the queue apply, as for a traversal without a document |
| no response, network error, 204 / 205, download | as the navigation; not known before the fetch | as above |
| scheme without a document, at the top level | the event is fired; no prompt (§0, 9). In a frame: the row "a frame navigated by its page" | — |
| superseded navigation | each navigation has its check | §5.4 |
| close of a tab or the window | the tab's thread; all | `closing` becomes `None` when the browser gives the answer to a prompt of a close; no message back is needed |
| end of the application; the browser's end closes | all, no prompt; nobody | — |
| a frame navigated by its page, in-process or in a thread | the page's thread, for that one frame | the frame keeps its document; no `load` event. What else, below the table |
| the page of a frame navigates or closes | with the page | the frame's event has fired and its document stays |
| a frame navigates itself | not built (`#11-frame-cannot-navigate-itself`) | that PR calls the function of the row "a frame navigated by its page" |
| a frame is removed | no check: destroyed, not unloaded | — |
| app mode | §7 | — |

**A refused load of a frame** leaves the element as a load without a document (204) does today, for each of the three kinds of request of `try_load_iframe_entity`: `loaded_src` and `loaded_srcdoc` take the attributes, and the frame is no longer in the list of lazy frames. For `Attributes` and `Resume` the attributes were processed, and the next pass would ask again otherwise. For `Navigate`, which is `window.open(url, name)`, it is the order of *navigate*: step 12 ends the lazy loading of the container, and step 21 puts this navigation in the place of an earlier one, which a `src` set before it had started. Both come before the check (25.1), so a refusal does not bring the earlier one back, as for the top document (§5.4). `remove_lazy_pending` stays before the ask. What is lost if `src` is set after the `window.open` is in §8, 15.

**What a listener queued.** Its own navigations and `window.open` are refused while it runs (*navigate* step 10, *window open steps* step 1). `history.back()` and `location.reload()` from a listener were lost with the document until now (umbrella §8, 7); after Stay the document lives, so they run in the next turn with a check of their own, as their steps in the spec's traversal queue would. Storage changes, posted messages and timers run as after any task. A listener that calls `location.reload()` each time asks each time; §5.4 says why this is no trap.

### §5.7 Sticky activation

`StickyActivation` (NEW) is a marker component beside `UserActivation` in `crates/core/elidex-ecs/src/dom/global_root.rs`. `EcsDom::notify_user_activation` inserts both. `consume_user_activation` removes the other one only, and no function removes this one. `has_sticky_activation` (NEW) reads it, for the prompt; nothing in the VM reads it. So it is written wherever the timestamp is written, and needs no message of its own.

## §6. PR 3c: sticky activation is carried over

Without 3c a new document starts without it, so a page that was reached by a link of the same site shows no prompt until the user touches it.

*Apply* step 14.12.2 asks for all of these:

| Condition | Where elidex has it |
|---|---|
| (a) the old document's Window has sticky activation | `replace_document` reads it before the unload. For a frame: in-process directly; for a thread the answer to `BeforeUnload` carries it (below) |
| (b) the old document's origin is the same as the new one's | `HostDriver::origin` of the old one; for the new one the origin that its builder installs. An error document has an opaque origin, which equals none |
| (c) the new document was not created via cross-origin redirects | not there today: `LoadedDocument::redirected` is true for every redirect. NEW: `receive_document` gets the origin of the request and computes Fetch's *redirect-taint* with it; `LoadedDocument::cross_origin_redirects` (NEW) |
| (d) a reload, or both of: | the cursor operation |
| (d1) the entry's *initiator origin* is not null and is the same as the new document's origin | NEW field of `HistoryEntry`. `handle_navigate` gets the initiator: `None` for the address bar (*navigate* step 3, an opaque origin), the current document's origin for links, forms and `location` (6.3) |
| (d2) the entry's document state never had a document of (c) | NEW field of `HistoryEntry` |

- **The taint** is a term of Fetch, so its function is in elidex-net: `has_redirect_taint(origin, url_list)` (NEW, `redirect.rs`), true if *redirect-taint* is not "same-origin". `Response::is_redirect_tainted`, which exists there, is another fact: true once any hop changed the origin. The redirect-taint leaves out a hop away from an origin that is the request's own. A request of A to A that is redirected to B has the flag and no redirect-taint; one that comes back to A has both. The flag stays, since the response classification of CORS reads it. The doc comment of each names the other.
- **The origin of the request.** For `Push` and `Replace` it is the initiator. For a reload and a traversal it is the origin of the current document, not the initiator in the entry: *apply* step 12.8.4 says "as if navigable navigated itself" and takes the navigable's active document as the source, and `history.back()` gives its own document (§7.4.3, *traverse the history by a delta* 3.1). The initiator in the entry is for (d1) alone.
- **The entry.** Both facts belong to the *document state* (§7.4.1.2). Entries of one document share it, and it stays the same when a reload or a traversal makes a new document for an entry. `document_sequence` cannot say this: it is the identity of the document, and `commit_rebuilt_document` gives the rebuilt entry a new one, which its neighbours do not get. So `HistoryEntry` gets a second identity, `document_state: u64` (NEW), from a counter of its own. `push` and `replace` take a new one; `push_same_document` copies it; `replace_same_document` and `commit_rebuilt_document` keep it. With no entry to copy from, which is the case for a tab that starts without a URL, `push_same_document` takes a new number and the facts of a document without an initiator (`None`, false). `document_sequence` keeps its meaning and all of its readers.
- **The facts** are one value, `DocumentStateFacts { initiator, cross_origin_redirects }` (NEW), with private fields. `push` and `replace` take it as an argument, and `push_same_document` copies it. Only one function changes it after that: `NavigationController::record_rebuilt_document` (NEW), called by `commit_rebuilt_document`. It keeps the initiator and turns (d2) on, never off, in every entry with the same `document_state`. So the copies cannot come apart. App mode, whose navigations ask nobody (§7), passes the facts of a document without an initiator; nothing reads them there.
- **The rule** is one pure function, `carries_sticky_activation` (NEW), in `crates/shell/elidex-navigation/src/sticky_carry.rs` (NEW), used for the top document and for frames.
- **The value** goes to the new World in `DocumentActivation` (`document_activation.rs`), which every builder already takes. The Window entity is created by the first bind, so `run_initial_scripts` inserts the component inside its bracket, before the first script, through `bound_dom_mut`. Basis: *update document for history step application* sets it in step 6, before "scripts may run".
- **Frames.** When the page navigates the frame, the initiator is the page. When a frame navigates itself (`#11-frame-cannot-navigate-itself`), it is the frame's document. That plan makes the initiator one value, `FrameCreator` with an `origin`. Condition (d1) of a frame reads that value; 3c adds no second parameter or field for it. Whichever of the two lands second changes to the shared value.
- **A frame thread's activation.** Both answers of `FrameAnswer` get `activated: Option<SecurityOrigin>` in 3c: the origin if the frame's Window has sticky activation. The page's thread is in the check until the commit starts, so no input reaches the frame through it in between.
- **New tab.** `ContentToBrowser::OpenNewTab` gets the opener's origin as the initiator of the first entry. There is no old document in a new tab, so nothing is carried then; it matters when the user comes back to that entry later.
- What follows from the rule: a page typed in the address bar never gets it, also when the user later goes back to it; a reload of it does.

## §7. App mode

`App::new_interactive_with_url` is the only constructor of app mode, it is marked `#[allow(dead_code)]`, the module `app` is private, and only the files `app_test_support.rs` and `app_unload_tests.rs` call it (verified 2026-12-26: `/usr/bin/grep -rnE 'new_interactive_with_url|interactive: Some' crates --include='*.rs'`; the control hit is the definition). `run` and `run_url` build threaded mode. So a prompt in app mode has no user.

**Decision: app mode goes on as if no prompt were possible.** `navigate`, `traverse_to` and `close_documents` fire the event and continue. They ask through one function, `App::ask_inline_document` (NEW), which drops the answer and has the comment that says why. The three callers need no pending state, and no turn loop gets a new exit. When `#11-app-mode-second-navigation-driver` ends the second driver, app mode gets the prompt with the driver it then shares. Basis: CLAUDE.md, "One issue, one way" and no dead code; the behaviour is that of main.

**If the prompt is wanted there anyway**, it is a PR 3d with this design. `InteractiveState::pending_unload` (NEW) holds one of: navigate (URL, type), traverse (index, URL), close. One function, `App::ask_then` (NEW), asks and either goes on or stores the value; the three callers use it, and the answer goes on from the stored value without a second ask. While it is set, no task of the document runs: `pump_inline_tasks`, the input arms of `handle_window_event_inline` and `process_pending_navigation` return at once. The turn loop gets a fourth exit, "a prompt is open". `apply_traversal` reports "handled", so a held `deferred_navigation` is dropped as for a traversal that moved; after Stay it is lost, which the other design cannot avoid without a queue. `CloseRequested` does not end the loop until the answer.

## §8. Known differences

Each row is one of two kinds. *Allowed*: the spec leaves it open, with the place that says so. *Defect*: the spec says something else, and a slot has it.

| | What elidex does | Kind |
|---|---|---|
| 1 | The prompt comes after all events. In the spec the first document that wants one asks in its own task, and later documents of the same event loop get their event after the answer. Script can see only that the time between two events does not include the prompt. The number of events, their order in the tree and the result are the same. Between event loops the spec gives no order | allowed: the note at *pause* lets the user agent try "alternatives to pausing, such as spinning the event loop", which runs the other documents' tasks while the prompt is open |
| 2 | After the prompt the unload counter of the document is 0 already, not above 0 | allowed: the same. No script runs in the document between the event and the answer (§5.3) |
| 3 | If only a frame in another thread wants the prompt, the page's thread stands still too, because it runs the check. In the spec the check runs *in parallel* and waits there (check 8), so the page's timers go on | defect: `#11-frame-thread-wait-has-no-limit`. It is the same wait, and one repair closes both: the check becomes a state of the navigation and not a call that blocks |
| 4 | The paint before the prompt shows the tree of the page as the listener left it, but not what the turn's full render would add: a canvas drawing, a scroll by script, a change inside a frame or in the set of frames. These come after the answer (§5.4) | allowed: *pause* step 3 is "if necessary" |
| 5 | The time in the prompt counts against the 30 seconds of an older navigation that waits for its service worker (§5.4) | allowed: the limit is elidex's own; Service Workers §2.1.1 leaves "imposed time limits (if any)" to the user agent |
| 6 | The prompt does not say which frame wants it | allowed: step 6.4.1, the message is "determined by the user agent" |
| 7 | A prompt of a navigation is answered with Stay without being shown while the user's close of the tab is open (§5.4) | allowed, as a reading: 6.4.2 asks whether "the user did not confirm the page navigation". The user's later wish to close the page takes the place of an answer, and it is not a confirmation. Leave would fetch a page that nobody sees and lose what the user typed without asking |
| 8 | The end of the application, and the end of the process from outside, ask nothing | allowed: §7.3.1.6, "User agents may destroy a top-level traversable at any time" |
| 9 | A tab that does not answer for `CLOSE_GRACE` can be ended by force, without its `unload` | allowed: the same |
| 10 | No `navigate` event for a traversal (check 4) | defect: elidex has no `navigate` event at all; not part of this program (umbrella §3) |
| 11 | App mode asks nobody (§7) | defect without a user: `#11-app-mode-second-navigation-driver` |
| 12 | The prompt is not exposed to assistive technology (§5.5) | not a rule of HTML; it is the state of the whole chrome |
| 13 | Until 3c: no carry-over | this program |
| 14 | A `Close` that is refused during the service-worker wait has run its listener in the middle of another navigation. If that one commits, a `pushState` or `replaceState` of this listener is lost with the old document (§5.4). In the spec it is a step of its own in the traversal queue | defect: `#11-session-history-task-queue-model`, which runs these steps one after the other |
| 15 | `window.open(url, name)` and then a `src` for the same frame, in one task: in the spec the `src` starts its navigation at once and wins. elidex reads the attributes later and cannot see the order, so the `src` is not loaded if the first one has no document or is refused | defect, on main for a 204 too: `#11-frame-navigable-created-at-reconcile`, the same cause |

## §9. The PRs

| PR | Content | Main afterwards |
|---|---|---|
| 3a | §4: the family of a network handle; `app/tab_close.rs`; the window's close; `activate_tab`; `is_finished`; tests C1 to C6d | the browser thread does not wait for a content thread at a close; a tab whose thread does not end can be removed; a hidden neighbour wakes up. No refusal yet |
| 3b | §5: sticky activation, `returnValue`, `may_unload`, the paint, `Close`, the prompt; tests C7 to C25c; the slot's parts (b) and (c) but for the carry-over | a user can keep a page that asks for it, if this page was touched |
| 3c | §6: the carry-over; tests C26 to C31 | the third condition is complete; the slot closes |

- 3a is useful alone and adds nothing without a use. Its commits are: (1) elidex-net: the family, `end_family`; (2) the close. 3b needs it: with the join of main a prompt at a close is a deadlock.
- In 3b nothing can go first without being dead: the component, the string and the sandboxing flag have no other reader. The commits are: (1) the split of the render, which changes no behaviour; (2) `StickyActivation`; (3) `feat(vm)`: §5.2; (4) the answers of the documents and frames; (5) `Close` in the event loop; (6) the prompt and the refusals.
- 3b is cut after the document-turn PR lands: it edits the scan in `pump_turn_within` and the frame thread's loop, and that PR changes both functions. That PR does not touch the two render functions that 3b splits. 3a has no order with it: the family is given by `create_sibling_handle`, whoever calls it, and if that PR is second, its documents are in the family without a further change. The two PRs edit the same function, so the second one merges. With the display-list program's change of the list messages there is no order: `ask_user` calls the function that sends the list, whatever it does.
- 3c after 3b. Between them elidex asks too rarely, never too often.
- The comment block at `popups_allowed` in `crates/script/elidex-script-session/src/engine.rs` says that the shell has no modal gate; the doc comment of `modals_allowed` (`crates/core/elidex-plugin/src/sandbox.rs`) names one gate site. Both are corrected in 3b. The predicate stays in `elidex_plugin::sandbox`; the trait gets no method.

**Risks.** Any test that sends an activating input and cancels `beforeunload` now blocks unless its browser end is closed or answers. A test that hangs there is found by its time limit, not by an assertion; the harness of §10 answers with a limit of its own. The form lane's program also changes the parameters of `handle_navigate`; 3c is cut on what is on main then.

## §10. Cells

**On main** says what the cell finds on the base of the PR that adds it. "Red": the behaviour is not there. "Guard": it is there already, and the cell keeps it. "New": the function is not there.

**Harness (3a).** An `App` from `app_at` (`app_test_support.rs`) with a `TabManager`; each tab is one half of a `channel_pair`, and the test has the other half in a thread that waits for the test's word. A wait of a test for something that must happen has a limit of 20 s, as the frames' tests have. The test sets `network_process` and, for C2, a `WebStorageManager` on a directory of its own; both are fields that a test module under `app` can reach. The network client of C2b may reach local addresses: `client` of `content/iframe_error_document_tests.rs` moves to `net_test_support.rs`, where both can use it. No test needs an `ActiveEventLoop` (§4).

**Harness (3b).** `answering(browser, during_wait, [answers])` (NEW, `content_unload_prompt_tests.rs`) moves the browser's end into a thread that reads messages, sends `during_wait` when a request to the service worker comes, answers each `UnloadPrompt` with the next answer, and records everything. It answers the request to the service worker itself after `during_wait`, and keeps its end until the test finishes it, so that a turn can follow the last answer. A prompt without an answer left is recorded and gets no answer, and the test fails on the record. "Touched" is a click through the state's input handler, not a call of the component; a frame in a thread is touched by a `KeyEvent` on its channel. "Asks" is a page that is touched and whose listener calls `preventDefault()`. The frames in threads are `stub_frame` and `posting_thread` of `content/iframe/unload_tests.rs`. The stub's wait while it is held has the limit of 20 s, and it notes if the limit ends it, so a wait in a circle fails the test and does not hang it.

**Harness (chrome).** The body of the closure in `handle_redraw_with_tabs` becomes a function `tabs_ui` (NEW, `app/render.rs`) that takes the `egui::Ui`, so a test runs it on an `egui::Context` without a window, as the tests of `app/chrome_fonts.rs` do. `handle_keyboard_threaded` only takes the winit event apart; what it does is `handle_key` (NEW), with plain values, since a test cannot make a winit `KeyEvent`.

| Cell | Input | Expected | On main | Mutants it kills |
|---|---|---|---|---|
| C1 | a tab whose thread waits for the test's word; `request_close` | it returns; the tab is there and closing; after the word, the wake and one pump remove it | red: the call joins the thread | the join in `request_close`; no `remove_ended` |
| C2 | the same tab; a second close at 1 s, a third at 5 s (the time is a parameter, nothing waits) | the second does nothing; the third removes the tab without a join, and what another handle wrote to `localStorage` is on disk | red | no grace; force never; no `flush_dirty` |
| C2b | the thread of the tab waits in `fetch_blocking`, on a handle of the test's network process, for a server that does not answer; the forced removal | the fetch comes back with an error | red | no `end_family` |
| C2c | (elidex-net) a handle, its sibling, and a sibling of that one, each with a request to a server that does not answer; `end_family`; then a new sibling. Another handle of `create_renderer_handle` | the three requests end with an error; the new sibling is unregistered from the start; the other handle gets its answer | new | the sibling starts a family of its own; the ended family is not remembered; all clients are ended |
| C3 | two tabs of one origin; the last message of an ending thread is `StorageChanged` | the other tab gets it | red: the channel goes away before it is read | `remove_ended` before the drain |
| C4 | a tab's thread panics; then the user closes the tab | the tab stays until the close, then goes at once | guard | `remove_ended` takes tabs that are not closing |
| C5 | A was hidden by a switch to B; B closes | A is active and gets `VisibilityChanged { visible: true }` | red | the removal only sets `active_id` |
| C6 | the window closes with three tabs, one slow | `is_finished` is false until the third is gone; also false with a tab that opened meanwhile | new | true at the request; true with a tab left |
| C6b | the last tab is closing for 5 s; the window's close | the tab is removed in the call, and `is_finished` is true without a pump | new | the check compares the tabs before and after a pump |
| C6c | the thread of the last tab has panicked; the window's close | the same | new | the same |
| C6d | threaded mode before the first tab is made; app mode | `is_finished` is false | new | the check looks only at the number of tabs |
| C7 | the four conditions, one table: touched, `modals` allowed, and canceled only / `returnValue = 'x'` only / a handler that returns a string / neither / `returnValue = ''` only | prompt, prompt, prompt, none, none | red for the first three | either half of (iv) missing; the payload is not written |
| C7d | (elidex-js) the payload after a dispatch: `e.returnValue = 'x'`; a handler that returns `'x'`; a string of one lone surrogate; `'x'` in one listener and `''` in the next | `x`; `x`; not empty; empty | new | the payload is written only once; only if the string is not empty |
| C7b | asks, but not touched; asks, in a frame of the same origin with `sandbox="allow-scripts allow-same-origin"`, where the click on the page touches both | no prompt; the navigation commits | guard | condition (iii) or (ii) missing |
| C7c | touched, then a pop-up consumed the activation; asks | prompt | red | the prompt reads `UserActivation` |
| C8 | asks; Stay, for each of: address bar, link, form GET, form POST, `location.href`, `replace`, `location.reload()`, `history.back()`, reload, back and forward messages | no request; same document and script state; same entries and cursor; no `unload`; the next navigation asks again | red | `may_unload` ignored at one of the two arms of `handle_navigate`; the entry is pushed before the ask |
| C8b | the same with Leave | the new document, `beforeunload,unload` | red (no prompt) | the answer is inverted |
| C8c | the listener changes the background of the body | the browser gets the new display list before the prompt | red | no paint; the prompt is sent first |
| C8d | a page that asks is scrolled by the wheel; reload, Stay; one turn | the list before the prompt and the list after it have the offset of the wheel | red | `crate::paint` builds the list without the scroll offset |
| C8f | a page at the top; a script calls `scrollTo`; one turn | the list that is sent has that offset | green | `ContentState::paint` does not take the offset of `ContentState`: the list is built at the top, and the clamp finds no offset in it to patch |
| C8i | a short page; one script appends a tall element and calls `scrollTo`, within the new page and past its end; one turn | the scroll state of the document has the new sizes and the offset of the page | green | no echo after the layout: `scrollIntoView` clamps to the old size |
| C8e | the listener only moves the focus to a field of the page, from a frame; Stay; one turn; a key | the key goes to the field; after the turn no frame has the focus, and the field of the frame has lost it | red | no `render_owed` |
| C8g | the listener changes nothing; Stay; one turn | layout has not run for the paint nor for the turn after it (`LAYOUT_RUNS`) | red (no prompt) | `crate::paint` always lays out |
| C8h | one script removes the stub frame B and gives the frame A, which asks, another `src`; the prompt of A comes from inside the rescan; Stay; one turn | the picture before the prompt has the end of B and a page list without B; the turn renders | red (no prompt) | `re_render` clears the mark at its end; the ask sends the page's list without the changes of the frames |
| C9 | N1 (reload, Leave) waits for the service worker; N2 is an address-bar URL, Stay | N1 sends no request | red | `begin` after the ask for `Push` |
| C10 | N1 (address bar, Leave) waits; N2 is a reload, Stay | N1 commits | red | `begin` before the ask for `Keep` |
| C11 | top and two frames all ask, one of them in a thread; address bar | one prompt; three events before it; for a reload one event | red | a prompt for each document; the round ends at the first that asks |
| C12 | only a frame asks; the frame in-process, then in a thread (a stub). When the prompt arrives, the test looks at the stub | one prompt; the stub is still held | red | the frames' answers are dropped; `FramesAsked` is dropped in the closure |
| C12b | a real frame thread that asks gets `BeforeUnload`; the test keeps the end that came with `WantsPrompt`, and sends a second `BeforeUnload` | no second answer for 200 ms; the end is dropped: the second answer comes. The same, and the frame's channel is dropped first: the thread ends | red | `WantsPrompt` answers without waiting |
| C12c | two stub frames answer `WantsPrompt`; Leave | both go on before they get `Unload` | red | the ends are kept after `may_unload` |
| C12d | the page asks, and its listener sets another `src` on a stub frame, which is then held. Stay; one turn. The same with Leave | one prompt while the frame is held; after Stay the turn asks the frame again, for its own navigation; after Leave nothing more is asked | red | `ask_user` calls the turn's render: it asks the held frame |
| C12e | the page asks, and its listener removes a stub frame. Stay; one turn | the frame is not asked; it gets `Shutdown` after the prompt was answered | red | `ask_user` calls the turn's render: it joins the frame before the prompt |
| C12f | an in-process frame asks and its listener changes its own background; Stay; one turn | the turn sends the frame's new display list | red | no `needs_render` |
| C12g | a real frame thread has answered `WantsPrompt`; the answer is not read, and the parent's ends are dropped | the thread ends | red (no prompt) | the thread keeps the sender of the answer while it waits |
| C12h | a real frame thread gets `ParentWaits`, and then its document changes and starts an animation; the end is dropped | no list during the wait, but the wish for a frame; the first list after it has the change | red | the lists are sent all the same; the thread never notices the end of the wait |
| C12i | a real frame thread, no prompt, a parent that does not read | a list at each frame | guard | a list is sent only if the one before was read |
| C12j | a page with a frame that asks and a stub frame; the first gets a new `src`; Stay | the stub gets `ParentWaits` before the prompt is answered, and its end is dropped with the answer | red | only the frames that were asked are told; the end is dropped before the wait |
| C13 | a frame that asks gets a new `src`; Stay; then two passes of the rescan; then another `src`, Leave | one prompt, the old document, no `load`; no further prompt; then the new document | red | the refusal does not record the attributes |
| C13b | `frame.src = '/b'; window.open('/c', 'f')` in one task; Stay; two more passes | one prompt, for `/c`; the frame keeps its document | red (no prompt) | a refused `Navigate` does not record the attributes |
| C13c | a frame that asks, outside the viewport, gets `loading = 'lazy'` and another `src`; one turn; `window.open('/c', 'f')`, Stay; then it comes near the viewport | one prompt; the frame keeps its document. The same with Leave and a 204 for `/c` | red; guard for the 204 | `remove_lazy_pending` after the ask |
| C13d | the same frame without the `window.open`; it comes near the viewport, Stay; two more passes | one prompt | red | a refused `Resume` stays in the lazy list |
| C14 | asks; `Close`, Stay; then `Close`, Leave | the turn goes on and a script runs; then the log ends with `unload` and the turn ends the loop | red | `Close` ends the loop after a refusal |
| C15 | asks; `Shutdown` | no prompt; `beforeunload,unload` | guard | `Shutdown` asks |
| C16 | a prompt is open; the browser's end is dropped | the wait ends, and the next turn ends the loop | red (no prompt) | a closed channel is Stay for ever |
| C17 | the thread of a tab is a stub that sends a prompt and waits for the answer. The browser reads the prompt; `shutdown_all`. The same without reading | the stub gets Stay, then `Shutdown`; without reading, its `recv` fails, then `Shutdown`; both times the call returns | red | the join before the answer; the join while the channel is held |
| C18 | the same stub. Its navigation prompt is open; the user closes the tab; it sends another navigation prompt, then the prompt of the close, which gets Stay; then a navigation prompt | the first gets Stay; the second gets Stay and is not shown; the close is shown; the last is shown | red | a prompt of a closing tab is shown; Stay to it clears `closing`; the rule goes on after a refused close |
| C18b | the reentrant buffer has a message and the channel has a mouse move, then `Close` | `Close` is handled in that turn | red (no `Close`) | the scan of step 1 knows only `Shutdown` |
| C18c | a tab on a real network; its close is asked about: Stay, then again Leave; then its thread ends | its network handles work until the tab is removed, and not after it | guard | the request or the answer ends the network |
| C19 | during the service-worker wait `Close`, Stay | the wait goes on and the navigation commits | red | `dispatch_or_buffer_reentrant` treats a refused close as an end |
| C20 | a link to `mailto:x` on a page that asks | one event, no prompt | guard | the last condition is not checked |
| C20b | a frame that asks gets `src = "mailto:x"`; Stay | one prompt; the frame keeps its document | red | the exception of C20 is applied to a frame |
| C21 | a prompt for a background tab; the user switches to it. A close of the window with prompts in two background tabs | not active before the switch; the first is active, after its answer the second | red | the prompt takes the screen; the second stays hidden |
| C21b | a press on Leave of a prompt, Escape, the next prompt at the same place (of another tab; of the same tab), the release | no answer to the next prompt | red (no prompt) | all prompts have the same ids |
| C21c | two tabs with a prompt of the close; the release on the reload button and Escape in one pass | the first tab gets `Reload`, the other nothing; the other is active | red (no prompt) | the next prompt is shown before the actions |
| C22 | `tabs_ui` with a prompt that the user can see: Escape; Enter; a click on Leave; Tab, Enter; Tab, Tab, Enter; a click on another tab's title | Stay; Stay; Leave; Stay; Leave; `SwitchTab` | red | the default is Leave; the first Tab goes to the tab bar; a modal layer |
| C22b | `tabs_ui`: Enter in the input of the pass that draws the prompt first; then a repeated Enter; then a new Enter | nothing; nothing; Stay | red | the prompt reads every key-down |
| C22c | a new Enter or Escape after the pass that measured the prompt; again after its tab was hidden and shown; once more | nothing; nothing; Stay | red (no prompt) | the measured prompt counts as seen |
| C23 | the address bar has `x.example`, the navigation is refused | the text is the URL of the page | red | no restore |
| C24 | `returnValue = 'secret'` | no recorded message to the browser has the text in its `Debug` form | guard | the string is sent |
| C25 | the prompt is open: a press, a move and a wheel over the page's area, `handle_key` with a key down, then with the shortcut for closing | nothing is sent for the first four; the close is requested | red | the input is queued and hits the page later |
| C25b | the prompt is open: release, key up, pointer left | the page's channel gets the three messages | red (no prompt) | everything is dropped |
| C25c | (content) a press on a link of a page that asks; Stay; the release from the queue | the link is not `:active` | red (no prompt) | — (with C25b: the release is dropped) |
| C25d | with and without the focus in the address bar: the keys that edit text; Alt with the left arrow; the shortcut that closes the tab | not taken; back, except in the address bar; the close, and the prompt of the navigation ends with Stay | red | the shortcut is taken after egui; Alt with an arrow is taken in the address bar; every key with the modifier is taken |
| C26 | (3c) the rule function: each of (a), (b), (c), (d1), (d2) false alone, for a link; a reload with (d1) and (d2) false | not carried; carried | new | one condition missing; a reload reads the entry |
| C27 | (3c) touched, a link of the same origin; the new page asks and is not touched | prompt | red | the value is not handed over; inserted on the old World |
| C28 | (3c) the same by the address bar; then a reload of that page after a touch; then back and forward to it | none; prompt; none | red for the second | the address bar passes the page's origin |
| C29 | (3c, elidex-net) `has_redirect_taint`. The request's origin is A: A→A, A→B, A→B→A. It is B: A→B. It is opaque: A→A, A→B | false, false, true; true; false, true | new | `is_redirect_tainted` is used; the request's origin is not read |
| C29b | (3c) a page of A that a page of C linked to; its reload is redirected to C; a link to another page of C, which is touched; back | prompt: (d2) stayed off | red | a reload passes the initiator of the entry as the request's origin |
| C30 | (3c) `pushState` on a page of a link; from another page, touched, back to that entry | prompt: the initiator is that of the page | red | `push_same_document` drops the facts |
| C30b | (3c) a page of a link does `pushState` (E1, E2); to another page and back to E2; E2 is reloaded and redirected through another origin; to another page, touched, and back to E1 | no prompt | guard; red if the facts go by `document_sequence` | (d2) is written by `document_sequence`; only on the reloaded entry |
| C31 | (3c) a frame in a thread, touched, gets a `src` of its own origin, not that of the page; and an in-process frame of the page's origin | not carried (d1); carried | red for the second | the frame's own origin is used as initiator |

**One mutant for each decision of §0:** 1: C11. 2: C16. 3: C1, C14. 4: C6, C21. 5: the umbrella's cell A12 stays green. 6: C7c, C26. 7: C24. 8: C8, C13, C23. 9: C20, C21. The held frame of §5.3: C12, C12b, C12c, C12g. The paint: C8c to C8h. I-8: C12d, C12e. The end of the loop: C6 to C6d.

Cells that change: `a_canceled_beforeunload_does_not_stop_the_document_from_ending` (`content_unload_tests.rs`) stays, because its page is not touched; its doc comment says so. The two cells of `app/tab.rs` that call `close_tab` move to `request_close`. The stubs in `content/iframe/unload_tests.rs` answer with a value. `sibling_handles_have_independent_unregistered_state` (elidex-net) stays: `unregister_renderer` still ends one client.

Not tested by a cell: that `about_to_wait` asks `is_finished`, and that winit stops then. §11 has it by hand.

## §11. File lengths and checks

- Now: `app/mod.rs` 961, `content/navigation.rs` 928, `content/event_loop.rs` 852, `app/threaded.rs` 791, `app/tab.rs` 371, `app/content_messages.rs` 523, `ipc.rs` 695, `content/iframe/lifecycle.rs` 598, `content/drain_host.rs` 342, `chrome.rs` 406, `app/render.rs` 364, `lib.rs` 913, `content/mod.rs` 905, `crates/shell/elidex-navigation/src/navigation.rs` 598, `crates/shell/elidex-navigation/src/loader.rs` 937, `crates/script/elidex-js/src/vm/host/events.rs` 808; in `crates/net/elidex-net/src/`: `broker/handle.rs` 872, `broker/dispatch/mod.rs` 794, `broker/register.rs` 435, `redirect.rs` 769. None is over 1000, so no split comes first.
- Near it: `app/mod.rs` gets the `mod` lines, a line in the `CloseRequested` arm and the check in `about_to_wait`; everything else of 3a is in `app/tab_close.rs`. `content/navigation.rs` gets the two early returns (3b) and a parameter (3c); the rule and the ask are in their own files. `loader.rs` gets one field, one parameter and one call; the taint is in elidex-net. `lib.rs` and `content/mod.rs` get one function each, cut out of what is there. If one of them passes 1000 in the PR, its split goes first as a PR of its own.
- New test files: `app/tab_close_tests.rs` (NEW), `content_unload_prompt_tests.rs` (NEW), `app/unload_prompt_tests.rs` (NEW), `content_sticky_carry_tests.rs` (NEW).
- `cargo test -p elidex-ecs -p elidex-plugin -p elidex-net -p elidex-js -p elidex-navigation -p elidex-shell --all-features`, `mise run lint`, `mise run check-default`, `mise run trip-wires`, `mise run doc`.
- By hand, once in 3a: close the last tab, and close the window with two tabs; the program ends.
- By hand, once in 3b: `cargo run --example hello -p elidex-shell -- page.html` with a page that asks: close the tab, close the window with two such tabs, reload, Escape.
- After 3a `git grep -nw close_tab -- crates/shell` finds nothing. Control: it finds hits at the base.
