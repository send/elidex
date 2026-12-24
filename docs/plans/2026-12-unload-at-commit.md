# `beforeunload` and `unload` are fired by the navigation

- Lane: DOM/form (L3). Umbrella of three PRs (§8). This memo is the umbrella and the plan of PR 1 and PR 2; PR 3 gets its own plan.
- Base for code cites: `4a0050eba`. Everything here was read, not run. Shell paths without a prefix are under `crates/shell/elidex-shell/src/`.
- Lands after T (its plan `2026-12-window-load-t-target-override.md` is on its branch), which gives `unload` its legacy target override.
- Closes `#11-unload-fires-for-failed-navigation` (PR 1) and `#11-unload-fired-by-callers-not-at-commit` (PR 2). PR 3 closes the parts (b) and (c) of `#11-beforeunload-event-object-and-prompt`.

## §0. What this decides

1. **Two functions, two places in each mode.** `PipelineResult::ask_to_unload` (NEW) is called at one place before the fetch, `PipelineResult::unload_with_frames` (NEW) at the one place where a new document is committed. The content thread and app mode are two navigation drivers (`#11-app-mode-second-navigation-driver`), so each place exists once in each; the order inside a place is in the function, not in the driver (§4). `dispatch_unload_events`, which fires both, goes away with its calls. Basis: HTML *navigate* step 25.1 is before the fetch (25.9), and *apply the history step* step 14.12 is after it.
2. **A document ends in one of two ways, and the code must say which.** `unload` = events, then destroy. `PipelineResult::destroy` (NEW) = no event. `teardown_document` becomes private to the module that defines these two, so no place in the shell can end a document without choosing. Basis: HTML §7.5.9 and §7.5.10 are two algorithms.
3. **The facts are on the Document entity**, as components in `elidex-ecs`: `Unloading` (NEW) and `Destroyed` (NEW). `destroy` marks; `fire_beforeunload` and `unload` do nothing on a destroyed document. So nothing is fired twice, whoever calls. `ContentState::shutdown_requested` says the same as `Destroyed` on the top document, so it is deleted (CLAUDE.md, "One issue, one way").
4. **`beforeunload` is fired for every navigation now; no prompt condition is needed first.** *Steps to fire beforeunload* step 4 has no condition. The conditions of step 6 guard the prompt, not the event.
5. **A canceled `beforeunload` no longer stops a navigation (PR 1).** By step 6 only the user's answer to a prompt can do that. elidex has no surface for a prompt, so step 6 is false and the result is always "continue" (§5). PR 3 adds the prompt with all of its conditions.
6. **Removing a frame fires nothing (PR 2).** HTML §4.8.5: the content document "is destroyed, not unloaded". Today both events are fired.
7. **While `beforeunload` or `unload` runs, the document's own navigations are refused**: *navigate* step 10, and *window open steps* step 1.

## §1. The order in the spec, and what elidex does

| Spec | Order | elidex today | Missing |
|---|---|---|---|
| *navigate*, HTML §7.4.2.2 | 6.2 not allowed: return. 10 unload counter > 0: return. 16 fragment: return. 20 ongoing is a traversal: return. 21 set the ongoing navigation. 22 `javascript:`: return. 25.1 check if unloading is canceled, for the *inclusive descendant navigables*. 25.2 canceled, or the ongoing navigation changed: return. 25.3 abort the document. 25.9 fetch | `handle_navigate`, `content/navigation.rs`; app mode `App::navigate`, `app/navigation.rs` | 10; 25.1 is done by the address-bar caller only |
| *checking if unloading is canceled*, §7.4.2.4 | one task for each document, none is left out (7), wait for all (8) | `dispatch_unload_events`, `pipeline/lifecycle.rs` | the documents of the frames |
| *steps to fire beforeunload*, §7.4.2.4 | 2 counter +1; 4 the event; 6 the prompt; 7 counter −1 | the same function | 2, 7; 6 is replaced by "canceled = stop" |
| *navigate to a javascript: URL*, §7.4.2.3.2 | a string result makes a document, without 25.1; other results change nothing | links, forms and `location` with this scheme do nothing (`BLOCKED_NAV_SCHEMES`, `resolve_nav_url`); a typed one is sent to the loader, which fails | the script is not run |
| *attempt to populate*, §7.4.5 | 5.1 superseded: stop. 5.4 network error or refusal: an error document. 5.5 attachment: download, no document. 5.6 not 204 / 205: a document | `receive_document`, `accept`, `publish_document` (`crates/shell/elidex-navigation/src/loader.rs`) | see §6 |
| *finalize*, §7.4.2.3.1 | 3 no document: return | — | — |
| *reload* and *traverse*, §7.4.3 | both go to *apply the history step* with the check on | the callers `Reload` and `chrome_traverse` (`content/message_dispatch.rs`) fire both events before the fetch; `location.reload()` and `history.*` (`content/drain_host.rs`) fire none | one place |
| *apply the history step*, §7.4.6.1 | 5 the check, for the navigables that may cross documents, **not their children**; 8.4 ongoing = "traversal"; fetch; 14.11 same document: no unload; 14.12 *deactivate*; 14.13 activate the entry | `handle_navigate` with `Commit` / `Keep` | 5 and 14.12 |
| *deactivate a document for a cross-document navigation*, §7.4.6.1 | 5.2 ongoing navigation = null; 5.3 unload the document and its descendants | `teardown_document` in `handle_navigate` | the events |
| *unload a document and its descendants*, §7.5.9 | 4 the children, 5 wait for all, 6 the document | `shutdown_all` of `IframeRegistry`, then the document; `Shutdown` has the document's events first | the order |
| *unload* a Document, §7.5.9 | 8 counter +1; 10 `pagehide`, then hidden; 12 `unload`; 18 cleanup; 20 destroy; 21 counter −1 | `dispatch_unload_events`, `teardown_document` | 8, 21; 10 is `#11-pageshow-never-fired` |
| *definitely close*, §7.3.1.6 | 1, 2 the check for all documents; 3 unload all, then destroy | the `Shutdown` message; `Drop for App` | the frames' `beforeunload`; app mode |
| *destroy a child navigable*, §7.3.1.6; *destroy a document*, §7.5.10 | no `pagehide`, `beforeunload` or `unload` | `retire_iframe_connection` → `unload_iframe_entry` | fires both |

## §2. How a document ends or stays

b = `beforeunload`, u = `unload`. "at commit" is place P2 of §4. "Today" is for the top document in the content thread unless said.

| Way | b by the spec | u by the spec | Today | Step |
|---|---|---|---|---|
| Address bar | yes, before the fetch | yes, at commit | both, before the fetch | *navigate* 25.1; *apply* 14.12 |
| Link; form GET; form POST | yes, before the fetch | yes, at commit | none | the same |
| `location.href`, `assign`, `replace` | yes, before the fetch | yes, at commit | none | the same |
| `location.reload()`, `history.go(0)` | yes, top document only | yes, at commit | none | *apply* 5, 14.12 |
| Reload button | yes, top document only | yes, at commit | both, before the fetch | the same |
| Back / forward buttons, new document | yes, top document only | yes, at commit | both, before the fetch | the same |
| `history.back()` / `go(n)`, new document | yes, top document only | yes, at commit | none | the same |
| Close of a tab or the window | yes, all documents | yes, at once | both; the document's `unload` before its frames' | *definitely close* 1 to 3 |
| Frame removed | no | no | in-process: both; thread: none | §7.3.1.6, §7.5.10 |
| Frame navigated (`src`, `srcdoc`, a named target), in-process | yes, that frame, before the fetch | yes, at the frame's commit | both, before the fetch | *navigate* 25.1; *apply* 14.12 |
| Frame navigated, its document in a thread | the same | the same | none | the same |
| The parent navigates or closes: its frames | fresh navigation and close: yes; reload and traversal: no | yes, before the parent's | in-process: both at the parent's commit; thread: none | *navigate* 25.1; *apply* 5; §7.5.9 step 4 |
| App mode: navigation, reload, traversal | yes | yes, at commit | none | as above |
| App mode: close | yes | yes | none; the pipeline is dropped | *definitely close* |
| Fragment only | no | no | none | *navigate* 16 |
| Same-document traversal, `pushState` | no | no | none | *apply* 14.11 |
| 204 / 205 | yes | no | a document is made, so as any answer | §7.4.5 step 5.6; *finalize* 3 |
| Download | yes | no | `Content-Disposition` is not read; a document is made, so as any answer | §7.4.5 step 5.5 |
| `javascript:` URL | no | only if the script gives a string | link, form, `location`: none, nothing runs; typed: both, then the load fails | *navigate* 22; §7.4.2.3.2 |
| Fetch failure or network error | yes | yes, by the error document | address bar, buttons: both, and the old document stays; others: none | §7.4.5 step 5.4 |
| Blocked: sandboxing, no `_top` right | no | no | none | *navigate* 6.2 |
| Blocked: framing refused (frame) | yes | yes, by the error document | in-process: both | §7.4.5 step 5.4 |

Greps for the "not implemented" rows, at the base: `/usr/bin/grep -rniE --include='*.rs' 'content-disposition' crates` finds only the multipart writer `crates/script/elidex-js/src/vm/host/multipart.rs`; the same command finds `content-security-policy`. `window.close`, `window.stop` and `document.write` have no native: the Window's table (`crates/script/elidex-js/src/vm/host/window.rs`) has `"open"` and neither of the others.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 10 | unload counter > 0 | `set_location` | ✓ | no |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 16 | fragment: no events | `handle_navigate`, first exit (unchanged) | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 21, 25.1 | begin, then ask | `handle_navigate` P1; `App::navigate` | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 22 | `javascript:` is not asked | P1 | ✗ (the script is not run, §6) | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 25.2 | superseded | `still_applies` before the fetch (unchanged) | ✓ | yes |
| WHATWG HTML §7.4.2.3.1 The usual cross-document navigation case | finalize 3 | no document: no unload | P2 is reached only with a document | ✗ (204 makes one, §6) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | check 1, 7, 8 | all documents, no early end | `ask_documents_to_unload` (NEW), PR 2 | ✓ | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | check 4 | the traversable first | no `navigate` event, and it is the only one asked | ✗ (`navigate` event) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | steps to fire 2 to 5, 7 | counter and event | `fire_beforeunload` | ✗ (event type: `#11-beforeunload-event-object-and-prompt` (a)) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | steps to fire 6 | the prompt | always false until PR 3 (§5) | ✗ (PR 3) | no |
| WHATWG HTML §7.4.3 Reloading and traversing | reload; traverse | `location.reload()`, `history.*`, buttons | `handle_navigate` with `Keep` / `Commit`; `traverse_to` | ✓ | yes |
| WHATWG HTML §7.4.5 Populating a session history entry | 5.4 | failure at the top level | the `Err` arm of `handle_navigate`: no unload | ✗ (no error document: `#11-failed-top-level-navigation-keeps-old-document`) | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | apply 5, 8.4 | ask, then begin | P1 for `Commit` / `Keep` | ✓ | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | apply 14.11 | same document | `handle_navigate`, second exit (unchanged) | ✓ | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | deactivate 5.3 | unload with descendants | P2 | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | with descendants 4 to 6 | children, wait, document | `unload_frames` (NEW), then `unload` | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | unload 8, 12, 20, 21 | counter, event, destroy | `PipelineResult::unload` | ✗ (10, 11, 13: `#11-pageshow-never-fired`) | no |
| WHATWG HTML §7.5.10 Destroying documents | with descendants | no events | `destroy` | ✓ | no |
| WHATWG HTML §7.3.1.6 Navigable destruction | destroy a child navigable | frame removed | `retire_iframe_connection`, PR 2 | ✓ | no |
| WHATWG HTML §7.3.1.6 Navigable destruction | definitely close 1 to 3 | close | the `Shutdown` arm; `Drop for App` | ✓ | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open steps 1 | termination nesting level ≠ 0: null | `native_window_open` | ✓ | no |

**Breadth**: K=1, M=21. M≥20: a split is recommended (§8).

### §3.1 User-input touch audit

- URLs typed or taken from a page reach P1 as before; no new parsing. The only new reading of the URL is its scheme (`javascript:`), a comparison on the parsed `url::Url`.
- The return value of a listener is not read until PR 3.
- `window.open` returns null before it parses its URL (step 1 is before step 4), but after the WebIDL conversions.

## §4. Where things live

| What | Where | Change | PR |
|---|---|---|---|
| "The unload counter is greater than 0" | `Unloading` (NEW), a marker on the Document, `crates/core/elidex-ecs/src/dom/document_unloading.rs` (NEW), beside `document_loading.rs` | `EcsDom::set_unloading` (NEW), `EcsDom::is_unloading` (NEW). A marker is enough: no message is handled and no other document's script runs inside a listener, so the counter never passes 1 (debug assertion). An in-process frame has its own `EcsDom`, so its mark is on another Document; the parent's listener has returned and the parent's mark is gone before the frame's listener runs | 1 |
| "The document is destroyed" | `Destroyed` (NEW), the same file | `EcsDom::mark_destroyed` (NEW), `EcsDom::is_destroyed` (NEW) | 1 |
| The order | `pipeline/document_end.rs` (NEW), `impl PipelineResult` | `ask_to_unload(url, frames)`: nothing for a `javascript:` URL; the document's `fire_beforeunload`, then the step `frames`. `unload_with_frames(frames)`: the step `frames`, then the document's `unload`. `frames` is a closure that the driver gives; app mode has no frames and gives an empty one | 1 |
| The three functions | the same file | `fire_beforeunload`: mark, event, flush, unmark. `unload`: mark, `unload` event, flush, unmark, `destroy`. `destroy`: `Destroyed`, `teardown_document`. `teardown_document` moves here from `lib.rs` and is private | 1 |
| `dispatch_unload_events` | `pipeline/lifecycle.rs` | deleted, with the cite of "§7.1.8", which is not a heading of the spec | 1 |
| **P1**, the ask: `ask_to_unload` | `handle_navigate`, after the same-document exits and before the service-worker request | `Push` / `Replace`: `OngoingNavigation::begin`, then ask; not for `javascript:`. `Commit` / `Keep`: ask, then `begin` | 1 |
| **P2**, the commit: `unload_with_frames` | `handle_navigate`, `Ok(accepted)` arm, **before** `publish_document` | the frames of the registry as the closure | 1 |
| Callers | `content/message_dispatch.rs` | `Navigate`, `Reload`, `chrome_traverse` only call `handle_navigate`; `end_ongoing_navigation` keeps one caller, `OngoingNavigation::begin`, and is folded into it | 1 |
| Close | the `Shutdown` arm | ask; frames; `unload`; always returns false | 1 |
| The content thread stops | `ContentState::shutdown_requested` | replaced by `PipelineResult::is_destroyed` (NEW) of the top document | 1 |
| App mode | `app/navigation.rs`: `navigate`, `traverse_to`, `load_url_into_pipeline`; `app/mod.rs`: `Drop for App` | `ask_to_unload` in the first two after their same-document exits; `unload_with_frames` in the third before `publish_document`; both in `Drop` for the inline pipeline. App mode has no ongoing navigation and no wait (`git grep -n OngoingNavigation` finds nothing under `app/`), so the order of the ask and `begin` exists in the content thread only | 1 |
| Refused navigations | `set_location` (`crates/script/elidex-js/src/vm/host/location.rs`), `native_window_open` (`window_dialogs.rs`) | read `is_unloading` of the VM's document | 1 |
| Frames: asked, unloaded, destroyed | `content/iframe/lifecycle.rs`: `ask_documents_to_unload`, `unload_frames` | replace `unload_iframe_handle` and `shutdown_all` of `IframeRegistry` | 2 |
| Frame threads | `content/iframe/types.rs`, `thread.rs` | the messages of §4.2 | 2 |

`fire_beforeunload` and `unload` are visible to `document_end.rs` and to `content/iframe/` only, so a driver cannot fire one of them without the order.

**Why P2 is before `publish_document`.** `accept` has decided that there will be a document, and `publish_document` cannot fail. It parses and fetches style sheets and scripts. In the spec these are tasks of the new Document, which run when it is active, so after the old one's `unload`. A cookie that an `unload` listener sets must be sent with these requests. Between P2 and the new pipeline no message is handled, so nothing sees a tab without a live document.

**These places serve `#11-pageshow-never-fired`:** `pagehide` is one statement in `PipelineResult::unload` before the event (step 10), and `pageshow` follows the commit. `history` state and scroll capture stay where they are; *activate history entry* step 1 saves after the unload, elidex at the start of `handle_navigate` (§6).

### §4.1 The order over frames

- The ask: the document first, then its frames in shadow-including tree order (`connected_iframes`); *inclusive descendant navigables*, HTML §7.3.1.5. Every document is asked, whatever the others answered. A reload or a traversal asks the top document only: its frames "would end up unloaded, not traversed" (§7.4.6.1).
- A frame's own navigation asks that frame only.
- `unload`: every frame, then the document. The spec leaves the order of siblings open; elidex uses tree order. `IframeRegistry` is a `HashMap`, so today's order is the hash order.
- An entry whose element is no longer connected, or is another incarnation, is destroyed without events: its element was removed, the diff has only not seen it yet.
- Frames in frames are not loaded (`#11-nested-iframe-loading`), so the depth is 1. When they are, each frame's pipeline does the same for its own frames.

### §4.2 Frames in threads

The spec wants two waits: for all `beforeunload` before the fetch (check, step 8), and for all children's `unload` before the document's (§7.5.9 step 5). The channel is two unbounded queues with no answer to a message; today `Shutdown` is sent and the thread joined.

| Message | Thread | Parent |
|---|---|---|
| `BrowserToIframe::BeforeUnload` (NEW), carries a one-shot sender | `fire_beforeunload`, then sends on it | waits on the receiver |
| `BrowserToIframe::Unload` (NEW) | `unload`, then the loop ends | joins |
| `BrowserToIframe::Shutdown`, a closed channel | `destroy`, then the loop ends | joins |

- The answer comes on its own channel, not as an `IframeToBrowser`. The parent then handles no other message while it waits, so nothing can navigate or re-enter there; the frame's other messages stay in order for the next turn. `TestTransientActivation` has this shape, but only in test builds: this is the first production message that carries a sender.
- The parent sends to all threads first, then runs its own documents, then waits for each. A thread that has ended closes the one-shot channel; that counts as done.
- `Activate` is sent when an entry is registered, so a registered thread is always in its loop when these messages arrive.
- **No listener in a frame thread waits for the content thread**, so the two cannot wait for each other. What such a thread is given (`make_out_of_process_entry` in `load.rs`), and how each part answers:
  - `IframeToBrowser`: three messages, none has an answer; the channel is unbounded, so a send does not wait.
  - `WindowRoutes::send`: takes the lock of the parent's mailbox and pushes. The parent holds that lock only inside `register`, `disconnect_all` and `take` (`messages.rs`), never while it waits. `iframe_connection_check` reads a reference count.
  - The network: `NetworkHandle::disconnected`; its answer channel is closed, so a blocking fetch returns at once.
  - Cookies and web storage: none is given; the document uses its own memory.
  - `transition_generation`: an atomic. The font database: process-wide locks held for a lookup, no script inside.
  - Workers of the frame: the window side has no blocking receive; `/usr/bin/grep -rnE 'fetch_blocking\(|recv_timeout|\.recv\(' crates/script/elidex-js/src` finds production code only in `worker_scope.rs`, `worker_thread.rs` and `sw_thread.rs`, which run in the worker's own thread.
- **The waits have no limit.** The spec's have none, and today's join at a removal or close has none. New is that a navigation of the parent waits too: a listener of a frame that does not return holds it. A slot of its own owns this (to be registered before PR 2); `#11-navigation-fetch-blocks-content-thread` is only about the fetch.
- **Messages that a thread sent before it ended.** The entry is out of the registry before `Unload` is sent, and `drain_frames` reads only the channels of registered entries, so a late `DisplayListReady`, `RequestFrame` or `DocumentLoaded` is dropped with the entry's channel. A `postMessage` of its `unload` listener to the parent is in the parent's mailbox: if the parent stays (the frame alone navigates) it is delivered in the next turn; if the parent is replaced, `disconnect_all` runs before the frames' `unload`, so it is not accepted.
- The thread's own `handle_navigate` (message `Navigate`; no production code sends it, `#11-oop-iframe-navigate-completeness`) calls `fire_beforeunload` before the build and `unload` before it replaces its pipeline.

### §4.3 A frame's navigation

`try_load_iframe_entity` today unloads the old entry and then loads. New order: ask, `load_iframe`, `unload` of the old entry, `register_iframe_entry` (which runs the new document's scripts). A frame always gets a document, an error document if the load fails, so its `unload` always comes. `load_iframe` fetches and builds in one call, so the new document's sub-resources are fetched before the old one's `unload`; §6 lists it. F (`docs/plans/2026-12-window-load-waits.md`) moves this sequence into a queue. The program of `#11-parent-display-list-holds-child-lists` changes how a frame's list reaches the page, in the same registry and message enums. Whichever of F, that program and PR 2 lands later keeps this order.

## §5. A second navigation, and the canceled event

**Messages during the service-worker wait.** P1 comes before the wait, so the wait is part of the fetch, as in the spec.

| During the wait of N1 | Result |
|---|---|
| a navigation N2 | N2 asks again (the spec asks for each navigation), begins, and N1 no longer applies (`still_applies`): N1 ends without `unload`. If N2 commits, one `unload` |
| a fragment navigation or a same-document step | no events; `still_applies` decides as today |
| `Shutdown` | asks, unloads, marks `Destroyed`; N1 reads the mark and returns |
| a message during a queued traversal | buffered by `dispatch_or_buffer_reentrant`, as today |

After the wait nothing handles a message until the commit, so the check before the fetch holds at P2.

**Navigations from inside a listener.** The VM only queues them.

- `location.*`: *navigate* step 10 returns, and it is before step 16, so `location.hash` too. `set_location` queues nothing.
- `window.open`: null at step 1, for every target. The step reads the event loop's level; in elidex only the document whose event is running can run script then, so that document's mark is the same fact.
- `location.reload()` and `history.*`: the spec has no such check for them. They stay queued. If the document stays they run in the next drain; if it is replaced they are lost with its VM (§6).
- The shell needs no check of its own: links and forms start from a user's input or a message, never inside a listener.

**The canceled event (PR 1).** Today `preventDefault()` ends the navigation or the close. By the spec the event has no such power: step 6.4.2 sets "canceled" only if the user, asked, does not confirm. Step 6's last condition, "showing an unload prompt is unlikely to be annoying, deceptive, or pointless", leaves the decision to show to the user agent. elidex cannot show one, and has already decided so for *cannot show simple dialogs* (`window_dialogs.rs`). So the honest state without a prompt is "continue".

**Which conditions belong where.** Sticky activation, the sandboxed modals flag and `returnValue` are read by step 6 only. Without a prompt they would be read and thrown away. They come with it, in PR 3: a prompt in the browser with an answer to the content thread; at most one for each check (`unloadPromptShown`); sticky activation on the Window entity beside `UserActivation`, carried over by *apply the history step* 14.12.2; `modals_allowed`; `returnValue` (needs the event type, VM P4); and a close that can be refused, which `shutdown` in `app/tab.rs` (send, then join) cannot express. PR 1 and PR 2 leave one place for the answer: the caller of `fire_beforeunload` at P1, in `Shutdown` and in `Drop`.

**Text of PR 1** says in one line: until there is a prompt, `beforeunload` does not stop a navigation.

## §6. Known differences

1. A failed load at the top level keeps the old document, so there is no `unload`. The spec makes an error document (§7.4.5 step 5.4) and unloads. `#11-failed-top-level-navigation-keeps-old-document` owns it; when it lands, a failed load commits the error document, so `unload` fires and the expected value of A2 changes. The comment of that test says so.
2. 204 / 205 and downloads make a document, so `unload` is fired. `#11-navigation-no-content-answer-makes-a-document` for the first; `#11-attachment-response-becomes-document` for the second. P2 needs no change when they are fixed.
3. `javascript:` URLs are not run.
4. `beforeunload` is a plain `Event` (`#11-beforeunload-event-object-and-prompt` (a)); no prompt until PR 3.
5. No `pagehide`, no change of visibility at the unload (`#11-pageshow-never-fired`).
6. `history.*`, `location.reload()` and `pushState` from inside a listener are lost when the document is replaced (`#11-session-history-task-queue-model`).
7. Scroll is captured before the events, not after `unload`.
8. A frame's new document fetches its sub-resources before the old one's `unload` (§4.3).
9. If the browser's end of the channel closes without `Shutdown`, the documents are destroyed without events. The spec allows it: "User agents may destroy a top-level traversable at any time" (§7.3.1.6).

## §7. Invariants and where they cross

- I-1: each document gets `unload` at most once, and exactly once if it is replaced or closed.
- I-2: `beforeunload` comes before the fetch of the same navigation, once for each navigation.
- I-3: no `unload` without a commit or a close.
- I-4: children are unloaded before their parent.
- I-5: `Destroyed` on the top document ⇔ the content thread ends.
- I-6: no navigation of a document starts while its event runs.
- I-7: a removed frame gets no event.

| Pair | Where they meet | What holds |
|---|---|---|
| I-1 × I-2 | reload waits, back commits | two asks, one `unload` (A4) |
| I-1 × I-3 | the load fails | asked, not unloaded, still alive (A2) |
| I-1 × I-4 | close with frames | frames are taken out of the registry as they are unloaded; a second call finds none |
| I-1 × I-5 | `Shutdown` during the wait | `destroy` marks; the navigation reads the mark (A5) |
| I-1 × I-6 | `location.href` in an `unload` listener | nothing is queued (A8) |
| I-1 × I-7 | removed in the parent's `beforeunload`, not yet diffed | not connected: destroyed, no event (B4) |
| I-2 × I-3 | 25.1 and 14.12 | two places, so a failure lies between them |
| I-2 × I-4 | order | the ask is parent first, the unload child first (B3) |
| I-2 × I-5 | `Shutdown` after an ask | the close asks again, by *definitely close* step 2 |
| I-2 × I-6 | `location.href` in `beforeunload`, then the load fails | not run afterwards (A8) |
| I-2 × I-7 | reload with frames | the frames are not asked, but unloaded (B3) |
| I-3 × I-4 | the parent's load fails | its frames stay |
| I-3 × I-5 | between P2 and the new pipeline | `Destroyed` is on the old document, which nobody reads before it is replaced |
| I-3 × I-6 | a refused navigation | no ask, no `unload` |
| I-3 × I-7 | removal | neither a commit nor a close |
| I-4 × I-5 | close | the top document is marked last |
| I-4 × I-6 | a frame's listener | its own mark; the parent runs no script then |
| I-4 × I-7 | a removed frame at the commit | destroyed in the same pass, before the parent's `unload` |
| I-5 × I-6 | `Unloading` and `Destroyed` | `unload` clears the first before `destroy` sets the second |
| I-5 × I-7 | a destroyed frame | the loop reads the mark of the top document only |
| I-6 × I-7 | a frame removed by the parent's listener | *destroy* is not a navigation; not refused |

Neither style nor layout reads the two components, so `screen.rs` `Inputs` does not change.

## §8. The PRs

This is an umbrella: at least five axes meet (the way a document ends; who holds the document: top, in-process, thread, app; a second navigation; once-only and teardown; the order of session history), and M=21.

| PR | Content | Main afterwards |
|---|---|---|
| 1 | the components, the three functions, P1, P2, close, app mode, the refused navigations, the end of "canceled = stop". `unload_iframe_handle` calls `fire_beforeunload` and `unload` for an in-process frame, so a frame's events are what they are today | the top document follows §2; frames as before, but unloaded before their parent |
| 2 | removal without events, a frame's commit, the ask over frames, tree order, the thread messages | all rows of §2 but the known differences |
| 3 | the prompt (§5); its own plan, after VM P4's event type | a user can hold a navigation or a close |

PR 1 and PR 2 are not one PR: PR 2 has its own axes (threads, waits, connection of frames) and is reviewed against `content/iframe/`, which PR 1 leaves alone but for the calls in `unload_iframe_handle`.

**Order:** T → PR 1 → PR 2 → the plan of `#11-parent-display-list-holds-child-lists` and F. PR 2 settles the registry's order, the thread messages and the order of a frame's commit, which both build on. PR 1 does not wait for the reuse of the style and layout pass in a frame render, nor that for PR 1. PR 3 holds up neither.

**Commits, PR 1:** (1) `refactor(shell)`: `document_end.rs`, `teardown_document` private, `Destroyed`; (2) `refactor(shell)`: `shutdown_requested` → `is_destroyed`; (3) `fix(navigation)`: P1, P2, close, app mode, callers, cancel; (4) `fix(vm)`: `Unloading` read by `set_location` and `window.open`. **PR 2:** (1) removal is a destroy; (2) the frame's commit; (3) order and ask over frames; (4) the threads.

## §9. Cells

Unless said, the page is loaded with `handle_navigate`, its listeners append to `localStorage` of its origin, and the log is read in the document that is current at the end (`ContentState` hands its `web_storage` to each new pipeline). `sent_requests` is in `net_test_support.rs`.

| Cell | Input | Expected | On main | Mutants it kills |
|---|---|---|---|---|
| A1 | each of: link, form GET, form POST, `location.href`, `assign`, `replace`, `location.reload()`, `history.go(0)`, `history.back()`; address bar, reload, back, forward messages | `beforeunload,unload` | red for the first nine; guard for the last four | no ask at P1; no `unload` at P2; one caller keeps its call (a second `beforeunload`) |
| A2 | address bar, link, reload, back; no answer from the network | `beforeunload`; the same document stays, and its `click` listener still runs (while a failed load keeps the old document, §6 item 1) | red: address bar, reload, back log `unload`; link logs nothing | `unload` before the fetch |
| A3 | a link to `/next`, whose page has a style sheet `/s.css`; the `unload` listener calls `fetch('/u')`, the `beforeunload` listener `fetch('/b')` | requests `/b`, `/next`, `/u`, `/s.css` | red | `unload` before the fetch; after `publish_document`; the ask after the fetch |
| A4 | reload waits for the service worker; back (same origin) commits | `beforeunload,beforeunload,unload` | red: `unload` twice | `unload` at the start; the superseded navigation unloads |
| A5 | reload waits; `Shutdown` arrives | `beforeunload,beforeunload,unload`; no request is sent | red: `unload` twice | `Destroyed` not set; not read after the wait |
| A6 | `Shutdown` with a same-origin `srcdoc` frame, both log `unload` with their name | the frame, then the top document | red | the document first |
| A7 | `beforeunload` calls `preventDefault()`; address bar, reload, back, `Shutdown` | the new document is current; for `Shutdown`, `handle_message` returns false | red | the cancel is still obeyed, at P1 or in `Shutdown` |
| A8 | address bar; `beforeunload` listener: `location.href='/x'; location.hash='y'; r = window.open('https://[')`; the load fails; then a drain; then `location.href='/z'` and a drain | `r === null`, no exception; `/x` is not requested, the URL has no fragment; `/z` is requested | red | no check in `set_location`; the check in `window.open` after the URL is parsed; the mark is not removed |
| A9 | address bar; `beforeunload` listener calls `location.reload()` once; the load fails; a drain | one request for the current URL | guard | the check also in `native_location_reload` |
| A10 | `#frag` typed; same-document back; `pushState`; `javascript:0` typed; a link to `javascript:0` | an empty log | red for the typed `javascript:0` only | the ask before a same-document exit; no test for the scheme |
| A11 | one pipeline, log on its `<body>`: (a) `unload`, `unload`, `fire_beforeunload`; (b) `destroy`, `unload` | (a) `unload` once; (b) nothing | — (NEW functions) | either function ignores `Destroyed`; `destroy` fires |
| A12 | app mode: `navigate`, `traverse_to` (new document), a failed `navigate`; drop of the `App` | `beforeunload,unload`, twice; `beforeunload`; `beforeunload,unload` | red | the call is missing in `navigate`, in `traverse_to`, in `load_url_into_pipeline`, in `Drop` |
| B1 | an in-process frame is removed | nothing; its open socket gets a close (`drain_recorded_outgoing`) | red | removal unloads; removal only drops |
| B2 | an in-process frame's `src` changes; its listeners call `fetch('/b')` and `fetch('/u')`; the new page's script calls `fetch('/n')` | `/b`, the new `src`, `/u`, `/n` | red: `/u` before the new `src` | `unload` before the load; `unload` after the entry is registered |
| B3 | eight frames, one inserted later before the others; address bar; then the same with reload | address bar: `beforeunload` top, then tree order; reload: top only. Both: `unload` in tree order, then top | red | hash order; insertion order; the frames asked for a reload; not asked for a navigation; the document unloaded first |
| B4 | the top `beforeunload` listener removes a frame | that frame logs nothing | red: it logs both | the connection is not checked |
| B5 | a real frame thread, posts read with `capture_routes`: (a) `BeforeUnload`; (b) `Unload`; (c) `Shutdown` | (a) one post, then the answer, and the thread lives; (b) one post, the thread ends; (c) no post, the thread ends | (c) guard, others NEW | the answer before the event; `Shutdown` fires; `Unload` only breaks the loop |
| B6 | a stub thread in the registry waits 50 ms after each message. The page is controlled by a service worker, and the stub holds the browser's end of the content channel. (a) address bar; (b) `Shutdown` | (a) no `SwFetchRequest` has come when the stub answers `BeforeUnload`; (a), (b) when it has finished `Unload`, the shared log has no `unload` of the top document, and the stub has finished before the call returns | red | no wait for the answer; no join; the document first |
| B7 | a stub thread ends without an answer | the navigation commits | — (NEW message) | the closed channel is an error, or a wait without end |
| B8 | the thread's `handle_navigate` is called | posts of `beforeunload`, then `unload` | red | one of the two calls is missing |

Not testable in PR 1: the order of `begin` and the ask (steps 21 / 25.1 against 5 / 8.4), because without a refusal both orders give the same result. PR 3 brings the cells. Today's cells for it, `a_canceled_navigation_during_a_reload_still_stops_the_reload` and `a_canceled_history_step_during_a_reload_does_not_stop_it` (`content_redirect_commit_tests.rs`), rest on "canceled = stop" and go in PR 1.

Other cells that change: `addressbar_cross_document_nav_fires_unload` (A7 replaces it); the two `HOLE` cells of `content_history_pump_turn_tests.rs` and those of `content_history_phase_sep_tests.rs` that set or read `shutdown_requested`; T's cell T3, which calls `dispatch_unload_events`; `teardown_document_is_idempotent` and `rescan_remove_unloads_registered_iframe_through_teardown_chokepoint` (`content/iframe/lifecycle/tests.rs`), which move to `destroy`.

## §10. File lengths and checks

- `content/navigation.rs` 866, `content/event_loop.rs` 847, `lib.rs` 910 (shrinks), `app/mod.rs` 947, `app/navigation.rs` 724, `content/iframe/lifecycle.rs` 488, `crates/core/elidex-ecs/src/dom/mod.rs` 957 (one `mod` line). None passes 1000, so no split comes first. The cells go in new files: `content_unload_tests.rs` (NEW), `app_unload_tests.rs` (NEW), `content/iframe_unload_tests.rs` (NEW).
- `cargo test -p elidex-ecs -p elidex-js -p elidex-shell --all-features`, `mise run lint`, `mise run check-default`, `mise run trip-wires`, `mise run doc`.
- After PR 1, `git grep -nw -e dispatch_unload_events -e shutdown_requested -e end_ongoing_navigation -- crates` finds nothing, and `git grep -nF 'teardown_document(' -- crates/shell` finds code only in `document_end.rs`. Control: the same commands find hits at the base.
- Navigation is not one of the listed hot paths, so there is no speed table.
