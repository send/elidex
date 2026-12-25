# `beforeunload` and `unload` are fired by the navigation

- Lane: DOM/form (L3). Umbrella of four PRs (§9). This memo is the umbrella and the plan of PR 0, PR 1 and PR 2; PR 3 gets its own plan.
- Base for code cites: `8db5b1ccc`. Everything here was read, not run. Shell paths without a prefix are under `crates/shell/elidex-shell/src/`.
- `unload` already has its legacy target override (`dispatch_unload_events`, `pipeline/lifecycle.rs`); PR 1 keeps it when the event moves.
- Closes `#11-failed-top-level-navigation-keeps-old-document` (PR 0), `#11-unload-fires-for-failed-navigation` (PR 1) and `#11-unload-fired-by-callers-not-at-commit` (PR 2). PR 3 closes the parts (b) and (c) of `#11-beforeunload-event-object-and-prompt`.

## §0. What this decides

1. **A failed top-level load commits an error document (PR 0).** The old document does not stay. One function makes error documents, for frames and for the top level (§4). Basis: HTML §7.4.5 *attempt to populate the history entry's document* step 5.4. After this, every navigation that started its fetch ends in a commit or, for an answer with status 204 or 205, leaves the document that is there. That is the one case "asked, fetched, not replaced".
2. **Two functions, two places in each mode.** `PipelineResult::ask_to_unload` (NEW) is called at one place before the fetch, `PipelineResult::unload_with_frames` (NEW) at the one place where a new document is committed. The content thread and app mode are two navigation drivers (`#11-app-mode-second-navigation-driver`), so each place exists once in each; the order inside a place is in the function, not in the driver (§5). `dispatch_unload_events`, which fires both, goes away with its calls. Basis: HTML *navigate* step 25.1 is before the fetch (25.9), and *apply the history step* step 14.12 is after it.
3. **A document ends in one of two ways.** `unload` = events, then destroy. `destroy` = no event. Both are NEW methods of `PipelineResult`. `teardown_document` becomes private to the module that defines them, so no code in the shell can run the teardown without choosing one. A plain drop of a pipeline is still possible in Rust; the content thread destroys its document when its loop ends, whatever ended it (§5). Basis: HTML §7.5.9 and §7.5.10 are two algorithms.
4. **The facts are on the Document entity**, as components in `elidex-ecs`: `Unloading` (NEW) and `Destroyed` (NEW). `destroy` marks; `fire_beforeunload` (NEW) and `unload` do nothing on a destroyed document. So nothing is fired twice, whoever calls. `ContentState::shutdown_requested` says the same as `Destroyed` on the top document, so it is deleted (CLAUDE.md, "One issue, one way").
5. **`beforeunload` is fired for every navigation; no prompt condition is needed first.** *Steps to fire beforeunload* step 4 has no condition. The conditions of step 6 guard the prompt, not the event.
6. **A canceled `beforeunload` does not stop a navigation (on main since #1342; PR 1 keeps it).** By step 6 only the user's answer to a prompt can do that. elidex has no surface for a prompt, so step 6 is false and the result is always "continue" (§6). PR 3 adds the prompt with all of its conditions.
7. **Removing a frame fires nothing (PR 2).** HTML §4.8.5: the content document "is destroyed, not unloaded". Today both events are fired.
8. **While `beforeunload` or `unload` runs, the document's own navigations are refused**: *navigate* step 10, and *window open steps* step 1.
9. **What an `unload` listener queued for others is handed on before the document is destroyed** (§5.4).

## §1. The order in the spec, and what elidex does

| Spec | Order | elidex today | Missing |
|---|---|---|---|
| *navigate*, HTML §7.4.2.2 | 6.2 not allowed: return. 10 unload counter > 0: return. 16 fragment: return. 20 ongoing is a traversal: return. 21 set the ongoing navigation. 22 `javascript:`: return. 25.1 check if unloading is canceled, for the *inclusive descendant navigables*. 25.2 canceled, or the ongoing navigation changed: return. 25.3 abort the document. 25.6 a new entry with the URL. 25.9 fetch | `handle_navigate`, `content/navigation.rs`; app mode `App::navigate`, `app/navigation.rs` | 10; 25.1 is done by the address-bar caller only; 25.3 (§8) |
| *checking if unloading is canceled*, §7.4.2.4 | one task for each document, none is left out (7), wait for all (8) | `dispatch_unload_events`, `pipeline/lifecycle.rs` | the documents of the frames |
| *steps to fire beforeunload*, §7.4.2.4 | 2 counter +1; 4 the event; 6 the prompt; 7 counter −1 | the same function | 2, 7; 6 has no prompt |
| *navigate to a javascript: URL*, §7.4.2.3.2 | a string result makes a document, without 25.1; other results change nothing | links, forms and `location` with this scheme do nothing (`BLOCKED_NAV_SCHEMES`, `resolve_nav_url`); a typed one is sent to the loader, which fails | the script is not run (§8) |
| *attempt to populate*, §7.4.5 | 5.1 superseded: stop. 5.4 no response, or a refusal: an error document. 5.5 attachment: download, no document. 5.6 not 204 / 205: a document | `receive_document`, `accept`, `publish_document` (`crates/shell/elidex-navigation/src/loader.rs`); frames get an error document, the top level keeps its document | 5.4 at the top level (PR 0); 5.5, 5.6 (§8) |
| *finalize*, §7.4.2.3.1 | 3 no document: return. 5, 9 replace the entry, or append it | `commit_document` | an entry for an error document (PR 0) |
| *reload* and *traverse*, §7.4.3 | both go to *apply the history step* with the check on | the callers `Reload` and `chrome_traverse` (`content/message_dispatch.rs`) fire both events before the fetch; `location.reload()` and `history.*` (`content/drain_host.rs`) fire none | one place |
| *apply the history step*, §7.4.6.1 | 5 the check, for the navigables that may cross documents, **not their children**; 8.4 ongoing = "traversal"; 12.8 populate the entry; 14.11 same document: no unload; 14.12 *deactivate*; 14.13 activate the entry | `handle_navigate` with `Commit` / `Keep` | 5 and 14.12 |
| *deactivate a document for a cross-document navigation*, §7.4.6.1 | 5.2 ongoing navigation = null; 5.3 unload the document and its descendants | `teardown_document` in `handle_navigate` | the events |
| *unload a document and its descendants*, §7.5.9 | 4 the children, 5 wait for all, 6 the document | `shutdown_all` of `IframeRegistry`, then the document; `Shutdown` has the document's events first | the order |
| *unload* a Document, §7.5.9 | 8 counter +1; 10 `pagehide`, then hidden; 12 `unload`; 18 cleanup; 20 destroy; 21 counter −1 | `dispatch_unload_events`, `teardown_document` | 8, 21; 10 is `#11-pageshow-never-fired` |
| *definitely close*, §7.3.1.6 | 1, 2 the check for all documents; 3 unload all, then destroy | the `Shutdown` message; `Drop for App` | the frames' `beforeunload`; app mode |
| *destroy a child navigable*, §7.3.1.6; *destroy a document*, §7.5.10 | no `pagehide`, `beforeunload` or `unload` | `retire_iframe_connection` → `unload_iframe_entry` | fires both |

### §1.1 How a document ends or stays

b = `beforeunload`, u = `unload`. "at commit" is place P2 of §5. "Today" is main, for the top document in the content thread unless said. "By" is the PR that makes the row true, or the owner of what stays different.

| Way | b by the spec | u by the spec | Today | Step | By |
|---|---|---|---|---|---|
| Address bar | yes, before the fetch | yes, at commit | both, before the fetch | *navigate* 25.1; *apply* 14.12 | 1 |
| Link; form GET; form POST | yes, before the fetch | yes, at commit | none | the same | 1 |
| `location.href`, `assign`, `replace` | yes, before the fetch | yes, at commit | none | the same | 1 |
| `location.reload()`, `history.go(0)` | yes, top document only | yes, at commit | none | *apply* 5, 14.12 | 1 |
| Reload button | yes, top document only | yes, at commit | both, before the fetch | the same | 1 |
| Back / forward buttons, new document | yes, top document only | yes, at commit | both, before the fetch | the same | 1 |
| `history.back()` / `go(n)`, new document | yes, top document only | yes, at commit | none | the same | 1 |
| No response, or a network error | yes | yes, at the commit of the error document | address bar, buttons: both, and the old document stays; others: none, and it stays | §7.4.5 step 5.4 | 0 the commit; 1 the events |
| A navigation that another one superseded | yes | no | reload and back: `unload` although nothing is committed | §7.4.5 step 5.1 | 1 |
| Close of a tab or the window | yes, all documents | yes, at once | both; the document's `unload` before its frames' | *definitely close* 1 to 3 | 1; frames 2 |
| The browser's end of the channel closes | may be left out | may be left out | none; the document is dropped, not destroyed | §7.3.1.6, "may destroy a top-level traversable at any time" | 1 (destroyed, no events) |
| Frame removed | no | no | in-process: both; thread: none | §7.3.1.6, §7.5.10 | 2 |
| Frame navigated (`src`, `srcdoc`, a named target), in-process | yes, that frame, before the fetch | yes, at the frame's commit | both, before the fetch | *navigate* 25.1; *apply* 14.12 | 2 |
| Frame navigated, its document in a thread | the same | the same | none | the same | 2 |
| Frame: `src` changes in its fragment only | no | no | as a navigation: the frame is loaded again | *navigate* 16 | `#11-iframe-fragment-navigation` |
| Frame: `src="javascript:…"` | no | only if the script gives a string | an error document replaces the frame's document; events as a navigation | *navigate* 22 | `#11-javascript-url-navigation-not-run` |
| Frame navigates itself (`location.*`) | yes | yes, at the frame's commit | nothing happens: only the top pipeline's request is read | *navigate* 25.1 | `#11-frame-cannot-navigate-itself` |
| Blocked: framing refused (frame) | yes | yes, by the error document | in-process: both | §7.4.5 step 5.4 | 2 (the place) |
| The parent navigates or closes: its frames | fresh navigation and close: yes; reload and traversal: no | yes, before the parent's | in-process: both at the parent's commit; thread: none | *navigate* 25.1; *apply* 5; §7.5.9 step 4 | 2 |
| App mode: navigation, reload, traversal | yes | yes, at commit | none | as above | 1 |
| App mode: close | yes | yes | none; the pipeline is dropped | *definitely close* | 1 |
| Fragment only | no | no | none | *navigate* 16 | holds |
| Same-document traversal, `pushState` | no | no | none | *apply* 14.11 | holds |
| 204 / 205 | yes | no | the same | §7.4.5 step 5.6; *finalize* 3 | holds |
| Download | yes | no | `Content-Disposition` is not read; a document is made, so as any answer | §7.4.5 step 5.5 | `#11-attachment-response-becomes-document` |
| `javascript:` URL, top level | no | only if the script gives a string | link, form, `location`: none, nothing runs; typed: both, then the load fails | *navigate* 22; §7.4.2.3.2 | 0 (typed: nothing happens); the script: `#11-javascript-url-navigation-not-run` |
| Schemes with no document: `mailto`, `tel`, `sms`; for now `about`, `blob`, `data`, `file` | yes | no | address bar: both, and the page stays; others: none | §7.4.5 step 5.3; *finalize* 3 | 0 (no commit); 1 (the events) |
| Blocked: sandboxing, no `_top` right | no | no | none | *navigate* 6.2 | holds |

Greps for the "not implemented" rows: `/usr/bin/grep -rniE --include='*.rs' 'content-disposition' crates` finds only the multipart writer `crates/script/elidex-js/src/vm/host/multipart.rs`; the same command finds `content-security-policy`. `window.close`, `window.stop` and `document.write` have no native: the Window's table (`crates/script/elidex-js/src/vm/host/window.rs`) has `"open"` and neither of the others. `git grep -n 'take_pending_navigation()' -- crates/shell` finds production code only in `content/drain_host.rs` and `app/drain_host/host.rs`, both for the top pipeline.

## §2. Invariants and where they cross

- I-1: each document gets `unload` at most once, and exactly once if it is replaced or closed.
- I-2: `beforeunload` comes before the fetch of the same navigation, once for each navigation.
- I-3: no `unload` without a commit or a close.
- I-4: children are unloaded before their parent.
- I-5: when the content thread ends, its top document is `Destroyed`; and when the top document is `Destroyed` outside a commit, the loop ends in the same turn.
- I-6: no navigation of a document starts while its event runs.
- I-7: a removed frame gets no event.
- I-8: a navigation that started its fetch commits exactly one document: the answer's, or an error document. One that was superseded, met a close or has a scheme that makes no document ends before its fetch and commits none. One whose answer has status 204 or 205 ends after its fetch and commits none.

| Pair | Where they meet | What holds |
|---|---|---|
| I-1 × I-2 | reload waits, back commits | two asks, one `unload` (A4) |
| I-1 × I-3 | a superseded navigation | asked, not unloaded, still alive (A4) |
| I-1 × I-4 | close with frames | frames are taken out of the registry as they are unloaded; a second call finds none |
| I-1 × I-5 | `Shutdown` during the wait | `destroy` marks; the navigation reads the mark (A5) |
| I-1 × I-6 | `location.href` in an `unload` listener | nothing is queued (A8) |
| I-1 × I-7 | removed in the parent's `beforeunload`, not yet diffed | not connected: destroyed, no event, in-process or thread (B4) |
| I-1 × I-8 | the load fails | one `unload`, at the commit of the error document (A2) |
| I-2 × I-3 | 25.1 and 14.12 | two places; between them lie the wait and the fetch |
| I-2 × I-4 | order | the ask is parent first, the unload child first (B3) |
| I-2 × I-5 | `Shutdown` after an ask | the close asks again, by *definitely close* step 2 |
| I-2 × I-6 | `location.href` in `beforeunload` | not queued, so not run afterwards (A8) |
| I-2 × I-7 | reload with frames | the frames are not asked, but unloaded (B3) |
| I-2 × I-8 | a listener that queues a reload in every `beforeunload`, and no answer | the queue is in the old document's VM, which the commit destroys: one request (E9) |
| I-3 × I-4 | the parent's load fails | a commit like any other: its frames are unloaded before it |
| I-3 × I-5 | between P2 and the new pipeline | `Destroyed` is on the old document; no message is handled there, so the loop does not read it |
| I-3 × I-6 | a refused navigation | no ask, no `unload` |
| I-3 × I-7 | removal | neither a commit nor a close |
| I-3 × I-8 | failure against supersession | a failure is a commit, so `unload`; a superseded navigation is none, so no `unload` (E5) |
| I-4 × I-5 | close | the top document is marked last |
| I-4 × I-6 | a frame's listener | its own mark; the parent runs no script then |
| I-4 × I-7 | a removed frame at the commit | destroyed in the same pass, before the parent's `unload` |
| I-4 × I-8 | a frame's load fails | the frame commits an error document from the same maker; its old document is unloaded at that commit (B2) |
| I-5 × I-6 | `Unloading` and `Destroyed` | `unload` clears the first before `destroy` sets the second |
| I-5 × I-7 | a destroyed frame | the loop reads the mark of the top document only |
| I-5 × I-8 | the first load fails | the thread runs with an error document and ends by `Shutdown` like any tab (E4) |
| I-6 × I-7 | a frame removed by the parent's listener | *destroy* is not a navigation; not refused |
| I-6 × I-8 | an error document | it has no script, so it starts nothing; the user's reload starts a normal navigation |
| I-7 × I-8 | a frame with an error document is removed | destroyed, no event, as any frame |

Neither style nor layout reads the three components, so `screen.rs` `Inputs` does not change.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 10 | unload counter > 0 | `set_location` | ✓ | no |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 16 | fragment: no events | `handle_navigate`, first exit (unchanged) | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 21, 25.1 | begin, then ask | `handle_navigate` P1; `App::navigate` | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 22 | `javascript:` is not asked | `nav_scheme_allowed` at every entry, PR 0 | ✗ (the script is not run, §8) | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 25.2 | superseded | `still_applies` before the fetch (unchanged) | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 25.3 | abort the old document | none | ✗ (§8) | no |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 25.6 | the entry's URL is the requested one | `commit_document`, PR 0 | ✗ (the URL after a redirect that then fails, §8) | yes |
| WHATWG HTML §7.4.2.3.1 The usual cross-document navigation case | finalize 3 | no document: no entry, no unload | the outcome "no document", PR 0; P2 is reached only with a document | ✓ | yes |
| WHATWG HTML §7.4.2.3.1 The usual cross-document navigation case | finalize 5, 9 | replace, or append | `commit_document` for both kinds of document, PR 0 | ✓ | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | check 1, 7, 8 | all documents, no early end | `ask_documents_to_unload` (NEW), PR 2 | ✓ | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | check 4 | the traversable first | no `navigate` event, and it is the only one asked | ✗ (`navigate` event) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | steps to fire 2 to 5, 7 | counter and event | `fire_beforeunload` | ✗ (event type: `#11-beforeunload-event-object-and-prompt` (a)) | no |
| WHATWG HTML §7.4.2.4 Preventing navigation | steps to fire 6 | the prompt | always false until PR 3 (§6) | ✗ (PR 3) | no |
| WHATWG HTML §7.4.3 Reloading and traversing | reload; traverse | `location.reload()`, `history.*`, buttons | `handle_navigate` with `Keep` / `Commit`; `traverse_to`; the reload reads the entry's URL, PR 0 | ✓ | yes |
| WHATWG HTML §7.4.5 Populating a session history entry | 5.1 | superseded: nothing | `still_applies`, before the fetch | ✓ | no |
| WHATWG HTML §7.4.5 Populating a session history entry | 5.4 | no response: an error document | the `Err` arm of `handle_navigate`, of `load_initial_document` and of `load_url_into_pipeline`, PR 0 | ✗ (the content policy and embedder policy branches) | yes |
| WHATWG HTML §7.4.5 Populating a session history entry | 5.3; *attempt to create a non-fetch scheme document* 3, 4 | handled externally: no document; not supported: inline content | the scheme function in `elidex-navigation` (NEW), PR 0 | ✗ (the hand-off, §8) | yes |
| WHATWG HTML §7.4.5 Populating a session history entry | 5.5, 5.6 | download; 204 / 205 | none; `DocumentResponse::accept` | 5.5 ✗ (§8); 5.6 ✓ | yes |
| WHATWG HTML §7.5.7 Loading a document for inline content that doesn't have a DOM | 1, 5 | the error document | `error_document`, moved, PR 0 | ✓ | no |
| WHATWG HTML §7.4.6.1 Updating the traversable | apply 5, 8.4 | ask, then begin | P1 for `Commit` / `Keep` | ✓ | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | apply 12.8 | a reload or a traversal populates its entry | the same `Err` arm, PR 0 | ✓ | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | apply 14.11 | same document | `handle_navigate`, second exit: `begin`, then the step | ✓ | yes |
| WHATWG HTML §7.4.6.1 Updating the traversable | deactivate 5.3 | unload with descendants | P2 | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | with descendants 4 to 6 | children, wait, document | `unload_frames` (NEW), then `unload` | ✓ | no |
| WHATWG HTML §7.5.9 Unloading documents | unload 8, 12, 20, 21 | counter, event, destroy | `unload` | ✗ (10, 11, 13: `#11-pageshow-never-fired`) | no |
| WHATWG HTML §7.5.10 Destroying documents | with descendants | no events | `destroy` | ✓ | no |
| WHATWG HTML §7.3.1.6 Navigable destruction | destroy a child navigable | frame removed | `retire_iframe_connection`, PR 2 | ✓ | no |
| WHATWG HTML §7.3.1.6 Navigable destruction | definitely close 1 to 3 | close | the `Shutdown` arm; the window's close in app mode | ✓ | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open steps 1 | termination nesting level ≠ 0: null | `native_window_open` | ✓ | no |

**Breadth**: K=1, M=29. M≥20: a split is recommended; the program is four PRs (§9).

### §3.1 User-input touch audit

- URLs typed or taken from a page reach P1 as before; no new parsing. The only new readings of the URL are its scheme and, for the text of an error document, its host, both on the parsed `url::Url`; the host goes into a text node.
- PR 0: the requested URL becomes the URL of a session history entry and is sent to the browser as the URL shown, also when its load failed. Both already happen for a URL that loads. No part of a failed response is parsed or shown.
- The return value of a listener is not read until PR 3.
- `window.open` returns null before it parses its URL (step 1 is before step 4), but after the WebIDL conversions.

## §4. PR 0: a failed top-level load commits an error document

**Today.** `handle_navigate` sends `NavigationFailed` and returns `false`; the old document, the history and the URL shown stay. `load_initial_document` (`content/mod.rs`) returns `None`, so a tab whose first load fails has no document and its thread ends. App mode's `load_url_into_pipeline` logs and returns `false`. A frame already gets an error document, in `load_iframe` and in the thread's `handle_navigate` (`content/iframe/thread.rs`).

**The one maker.** `error_document` moves from `content/iframe/load.rs` to `pipeline/error_document.rs` (NEW), beside the other builders of `pipeline.rs`, and becomes `pub(crate)`. It has no URL, and the origin as the spec says (§7.5.7 step 1). Two things are new in it:

- **A text.** It takes a `LoadFailure` (NEW: `NoResponse`, `UnsupportedScheme`, `FramingRefused`, `NestedTooDeep`) and the host of the URL if there is one (`foo:x` has none; the sentence then names the kind only), and puts one short sentence into the body, as a text node, so no character of the URL is parsed as markup. Basis: §7.4.5 step 5.4.1, the content "should indicate to the user the sort of error that occurred". The words are elidex's own, not the spec's, and a comment says so. Without a text a failed load would be an unexplained empty page, which is worse than main. Who knows the kind says it: the function that looks at the scheme (below), `LoadError::FramingRefused`, the frame depth limit in `load_iframe`; everything else is `NoResponse`. `fetch_blocking` returns its error as a `String`, so DNS, TLS and refused connections are one kind.
- **A marker.** `ErrorDocument` (NEW), a component on the Document in `elidex-ecs`, set by the maker and by nobody else. Basis: the same step sets *saveExtraDocumentState* to false (5.4.3). It has two readers: `capture_scroll_on_leave` and app mode's two captures save nothing when an error document is left, so the entry keeps the offset it had; and `notify_navigation` (below).

The maker takes the four facts of the navigable that it reads (sandboxing flags, credentialless, depth, referrer); `parent_origin`, which it never read, is no longer passed. A top-level navigable gives no flags, depth 0 and no referrer. Its callers: `error_entry` and the thread's `handle_navigate` (frames, unchanged), `handle_navigate` and `load_initial_document` (content thread), `load_url_into_pipeline` (app mode). No second maker: `git grep -n 'pub(crate) fn error_document' -- crates/shell` finds one line (the test helper of the same name in `content/iframe_error_document_tests.rs` is private).

**The shape in each driver** is the one the frame thread already has: the load gives a document or an error; the error becomes a pipeline from the maker; then **one** commit tail runs for both. In `handle_navigate` the tail is today's `Ok` arm from the end of the old document to `notify_navigation`. Three things in it stop reading the URL from the pipeline, because an error document has none:

- `commit_document` takes the entry's URL as an argument: the committed document's URL, or the requested URL for an error document.
- `notify_navigation` sends the URL of the current entry (`current_url` of the controller) and `window_title` of that URL, as today. For a loaded document the two URLs are equal, since the commit writes the one from the other. `ContentToBrowser::UrlChanged` gains `error_document: bool`. For an error document the browser (`app/content_messages.rs`) shows the URL but does not call `record_visit`, and `current_origin` of the tab becomes `None`: a mistyped address is no visit, and the document does not have the URL's origin.
- A reload reads the current entry's URL: the `Reload` arm (`content/message_dispatch.rs`) and app mode's `ChromeAction::Reload`. Basis: *reload* names "the active session history entry's URL".

App mode's tail also moves `broker_keepalive` from the old pipeline to the new one, as the frame thread does; without it the network process ends with the old pipeline and no reload can succeed.

**What the old document queued for others** (storage changes, IndexedDB version changes, service-worker messages) is handed on in the tail, before the old document ends. On main a click handler that writes to `localStorage` and a link whose load then fails still send the change, because the document lives on; with PR 0 it does not. So the block of `pump_turn` that takes and sends becomes one function in PR 0, called by the tick and by the tail. PR 1 moves the second call into the order of §5.4.

`handle_navigate` returns `true` for an error document: a document was committed. `false` is left for a navigation that was superseded, met a close, or made no document. An error document gets no `history.state` seed and no restored scroll. The entry keeps both for a later load that succeeds: the state because nothing writes it, the scroll because leaving an error document saves none.

**By entry.** "Entry" is the session history entry. The URL shown is always the current entry's URL. `document.URL` of an error document is `about:blank`, the VM's value for a document without a URL, as in a frame today; no script runs in it to read it.

| Entry point | Spec path | History | URL shown | A reload then fetches |
|---|---|---|---|---|
| Address bar; link; form GET; `location.href`, `assign` | *navigate* 25.6 makes the entry; *populate* 5.4 gives it the error document; *finalize* 9 appends | one entry added, forward entries cleared | the requested URL | the requested URL |
| Form POST | the same | the same | the form's action URL | that URL, as a GET, as every reload today |
| `location.replace()` | *finalize* 5, 9 (replace) | the current entry is replaced | the requested URL | the requested URL |
| Reload button; `location.reload()`; `history.go(0)` | *reload*; *apply* 12.8; *populate* 5.4 | the entry is kept, its document is new | unchanged | the same URL again |
| Back / forward button; `history.back()`, `forward()`, `go(n)` to an entry that needs a new document | *traverse*; *apply* 12.8; *populate* 5.4 | the target entry becomes current, none added | the target entry's URL | the target entry's URL |
| The first load of a tab | as the address bar; the tab's first entry | one entry | the requested URL | the requested URL |
| App mode, each of the above | the same | the same | the same, through `chrome.set_url` | the same |

**What the embedder is told.** The notifications of every commit (URL, title, `NavigationState`, display list), then `NavigationFailed { url, error }` once, with the requested URL. App mode has no such message; it logs as today.

**Other answers.**

- A response with a status of 4xx or 5xx is a document, as today (`receive_document` only warns).
- A download makes a document today. PR 0 does not touch it; its slot owns it (§8).
- **No document at all.** From the scheme, at the top level only; from the answer, in frames too (§5.3). The load has a third outcome beside a document and an error: none. The navigation then ends as in *finalize* step 3: no entry, no commit, no `NavigationFailed`; the page stays, and `handle_navigate` returns `false`. One function in `elidex-navigation` decides it from the scheme, before the fetch:
  - `mailto`, `tel`, `sms`: schemes that are handled externally. Basis: §7.4.5 step 5.3, *attempt to create a non-fetch scheme document* step 3, "a mechanism that does not affect navigable". The list is in this function only. The hand-off itself is `#11-external-scheme-not-handed-off`.
  - `about`, `blob`, `data`, `file`: fetch schemes whose documents elidex does not load (`validate_url` lets only http and https through). The spec loads them; until elidex does, the page stays as on main, so that a click on `<a download href="blob:…">` does not lose it (§8 item 13).
  - Any other scheme (`foo:x`): an error document. Basis: step 4 of the same algorithm, "an error message because the specified scheme is not one of the supported protocols".
  - An answer with status 204 or 205 has the same outcome: `DocumentResponse::accept` gives no accepted response.
- A typed `javascript:` or `vbscript:` URL does nothing, as from a link, a form or `location` today. On main the address bar is the one entry that does not ask `nav_scheme_allowed` (`app/navigation.rs`): the load fails and the page stays. With PR 0 alone the page would be lost, and by *navigate* step 22 a `javascript:` URL does not replace it unless the script gives a string. So the `Navigate` arm (`content/message_dispatch.rs`) and app mode's `ChromeAction::Navigate` (`app/navigation.rs`) ask the same function, before anything else, in PR 0.
- A navigation that another one superseded has not fetched: after the service-worker wait `still_applies` returns before `receive_document`, and no message is handled between the fetch and the commit. So it makes no error document and sends no `NavigationFailed` (§7.4.5 step 5.1 is before 5.4). If the superseding navigation fails, that one commits the error document.
- A `Shutdown` during the wait: no fetch, no error document.

**`unload` in PR 0.** It fires where today's callers fire it: before the fetch for the address bar, the reload button and the back / forward buttons; not at all for the other entries. The commit of an error document runs today's teardown and no event. PR 0 leaves to PR 1: the place of `unload` (at the commit), the entries that fire none, and the `unload` of a navigation that is then superseded (A4, A5). No state between the two PRs is worse than main for `unload`: where main fired `unload` and then kept the document alive after a failure, PR 0 fires the same `unload` and the document is in fact replaced.

**What changes for the user.** After a failed load the page shows one sentence about the failure and the old page is gone, with its script state and form values. The URL shown is the one that failed. Back returns to the old page by a new fetch. A reload tries the failed URL again. Links to `mailto:` and the like leave the page alone.

**Tests on main that change.** The test harness has a network that never answers, and many tests read "the load failed" as "nothing was committed". After PR 0 the same harness commits an error document, so tests that assert the old contract change their expected values. The full list comes from a run of the shell suite at commit 3 of PR 0: every red test is read, and is either changed with its new value or shown to be a fault of the code. Known so far, by reading: `fragment_removal_rebuilds`, `body_bearing_same_page_fragment_is_cross_document` (`content_fragment_nav_tests.rs`); `a_failed_load_leaves_the_entry_and_the_cursor_untouched` (`content_redirect_commit_tests.rs`); `failed_traversal_ships_no_navigation_state`, `history_drains_before_navigation`, `replacestate_then_navigation_ordering`, `pure_navigation_turn_unchanged` (`content_history_drain_tests.rs`); `app_failed_traversal_load_leaves_cursor_unmoved`, `app_failed_traversal_does_not_cancel_trailing_sync_update` (`app_history_drain_tests.rs`); and `handle_navigate_reports_false_on_failed_load`, `handle_navigate_commit_op_is_success_gated`, `apply_traversal_delta_reports_no_supersede_on_failed_or_noop`, `failed_traversal_load_does_not_drop_trailing_history`, `failed_traversal_load_leaves_cursor_unmoved`, `same_turn_traversal_supersedes_and_discards_navigation` (`content_history_drain_tests.rs`); `app_failed_traversal_reinstates_the_superseded_navigation` (`app_history_drain_tests.rs`); `app_failed_mid_loop_load_does_not_move_the_document_marker` (`app_turn_completion_tests.rs`). The contract "a failed traversal does not supersede" has no case left: the traversal commits, the cursor moves, and a trailing same-turn `pushState` is canceled as after any new document. The other tests of `content_fragment_nav_tests.rs` that read `NavigationFailed` as the sign of a rebuild keep that sign. A gain: the harness can now reach the commit tail, which those doc comments list as not covered.

## §5. Where things live (PR 1 and PR 2)

| What | Where | Change | PR |
|---|---|---|---|
| "The unload counter is greater than 0" | `Unloading` (NEW), a marker on the Document, `crates/core/elidex-ecs/src/dom/document_unloading.rs` (NEW), beside `document_loading.rs` | `EcsDom::set_unloading` (NEW), `EcsDom::is_unloading` (NEW). A marker is enough: no message is handled and no other document's script runs inside a listener, so the counter never passes 1 (debug assertion). An in-process frame has its own `EcsDom`, so its mark is on another Document; the parent's listener has returned and the parent's mark is gone before the frame's listener runs | 1 |
| "The document is destroyed" | `Destroyed` (NEW), the same file | `EcsDom::mark_destroyed` (NEW), `EcsDom::is_destroyed` (NEW) | 1 |
| The order | `pipeline/document_end.rs` (NEW), `impl PipelineResult` | `ask_to_unload(frames)`: the document's `fire_beforeunload`, then the step `frames`. `unload_with_frames(frames)`: the step `frames`, then the document's `unload`. `frames` is a closure that the driver gives and that **receives the pipeline**, so it reads the document as the listener left it; app mode has no frames and gives an empty one | 1 |
| The three functions | the same file | `fire_beforeunload`: mark, event, flush, unmark. `unload`: `fire_unload` (NEW, private: mark, `unload` event, flush, unmark), take the effects (§5.4), `destroy`. `destroy`: `Destroyed`, `teardown_document`. `teardown_document` moves here from `lib.rs` and is private | 1 |
| `dispatch_unload_events` | `pipeline/lifecycle.rs` | deleted, with the cite of "§7.1.8", which is not a heading of the spec | 1 |
| **P1**, the ask: `ask_to_unload` | `handle_navigate`, before the service-worker request | The navigation is classified first. A fresh fragment navigation: the step, no `begin`, no ask (as today). A same-document traversal: `OngoingNavigation::begin`, then the step, no ask (as today). `Push` / `Replace` to a new document: `begin`, then ask. A `javascript:` URL does not get here: every entry refuses it first (§4). The outcome "no document" is decided after the ask and `begin`, before the service-worker request: `beforeunload` is fired, `unload` is not. `Commit` / `Keep` that rebuild: ask, then `begin` | 1 |
| **P2**, the commit: `unload_with_frames` | `handle_navigate`, the commit tail of PR 0, **before** `publish_document` or the error document is built | the frames of the registry as the closure | 1 |
| Callers | `content/message_dispatch.rs` | `Navigate`, `Reload`, `chrome_traverse` only call `handle_navigate`; `end_ongoing_navigation` keeps one caller, `OngoingNavigation::begin`, and is folded into it | 1 |
| Close | the `Shutdown` arm | ask; frames; `unload`; hand on the effects; flush the storage; always returns false | 1 |
| The content thread stops | `ContentState::shutdown_requested` | replaced by `PipelineResult::is_destroyed` (NEW) of the top document | 1 |
| The loop ends | `run_event_loop` (`content/event_loop.rs`) | after the loop: if the top document is not destroyed (the channel closed), the frames and the document are destroyed, without events | 1 |
| App mode | `app/navigation.rs`: `navigate`, `traverse_to`, `load_url_into_pipeline`; `app/mod.rs` | `ask_to_unload` in the first two after their same-document exits; `unload_with_frames` in the third at the commit tail. The window's close (`WindowEvent::CloseRequested`) calls `App::close_documents` (NEW): ask, `unload`, flush the storage for the inline pipeline. `Drop for App` only destroys: page script does not run in a drop, so a panic that unwinds through an `App` cannot panic again in a listener. App mode has no ongoing navigation and no wait (`git grep -n OngoingNavigation` finds nothing under `app/`), so the order of the ask and `begin` exists in the content thread only | 1 |
| Refused navigations | `set_location` (`crates/script/elidex-js/src/vm/host/location.rs`), `native_window_open` (`window_dialogs.rs`) | read `is_unloading` of the VM's document. The doc comment of `cannot_show_simple_dialogs` in the same file says the termination nesting level "is never nonzero here"; it is corrected (the return value does not change) | 1 |
| Frames: asked, unloaded, destroyed | `content/iframe/lifecycle.rs`: `ask_documents_to_unload`, `unload_frames` | replace `unload_iframe_handle` and `shutdown_all` of `IframeRegistry` | 2 |
| Frame threads | `content/iframe/types.rs`, `thread.rs` | the messages of §5.2 | 2 |

`fire_beforeunload` and `unload` are visible to `document_end.rs` and to `content/iframe/` only, so a driver cannot fire one of them without the order.

**Why P2 is before the new document is built.** `accept` has decided that there will be a document, or the load has failed and there will be an error document; neither `publish_document` nor the maker can fail. `publish_document` parses and fetches style sheets and scripts. In the spec these are tasks of the new Document, which run when it is active, so after the old one's `unload`. A cookie that an `unload` listener sets must be sent with these requests. Between P2 and the new pipeline no message is handled, so nothing sees a tab without a live document.

**These places serve `#11-pageshow-never-fired`:** `pagehide` is one statement in `unload` before the event (step 10), and `pageshow` follows the commit. `history` state and scroll capture stay where they are; *activate history entry* step 1 saves after the unload, elidex at the start of `handle_navigate` (§8).

### §5.1 The order over frames

- The ask: the document's event first. Then the frames that are **still** connected and current, in shadow-including tree order (`connected_iframes`); *inclusive descendant navigables*, HTML §7.3.1.5. A frame that the document's listener removed is not asked. Every remaining document is asked, whatever the others answered. A reload or a traversal asks the top document only: its frames "would end up unloaded, not traversed" (§7.4.6.1).
- A frame's own navigation asks that frame only.
- `unload`: every frame, then the document. The spec leaves the order of siblings open; elidex uses tree order. `IframeRegistry` is a `HashMap`, so today's order is the hash order.
- An entry whose element is no longer connected, or is another incarnation, is destroyed without events: its element was removed, the diff has only not seen it yet.
- Frames in frames are not loaded (`#11-nested-iframe-loading`), so the depth is 1. When they are, each frame's pipeline does the same for its own frames.

### §5.2 Frames in threads

The spec wants two waits: for all `beforeunload` before the fetch (check, step 8), and for all children's `unload` before the document's (§7.5.9 step 5). The channel is two unbounded queues with no answer to a message; today `Shutdown` is sent and the thread joined.

| Message | Thread | Parent |
|---|---|---|
| `BrowserToIframe::BeforeUnload` (NEW), carries a one-shot sender | `fire_beforeunload`, then sends on it | waits on the receiver |
| `BrowserToIframe::Unload` (NEW) | `unload`, then the loop ends | joins |
| `BrowserToIframe::Shutdown`, a closed channel | `destroy`, then the loop ends | joins |

- The answer comes on its own channel, not as an `IframeToBrowser`. The parent then handles no other message while it waits, so nothing can navigate or re-enter there; the frame's other messages stay in order for the next turn. `TestTransientActivation` has this shape, but only in test builds: this is the first production message that carries a sender.
- **The ask**, inside the closure of `ask_to_unload`, so after the document's own event: send `BeforeUnload` to the thread frames that are still connected, run the in-process frames, then wait for each answer. **The unload**: send `Unload` to all threads, run the in-process frames, join each thread, and only then the document's `unload`. A thread that has ended closes the one-shot channel; that counts as done.
- `Activate` is sent when an entry is registered. A thread that has it may still be building its document and running its initial scripts (`make_out_of_process_entry`); the messages queue behind that. So the wait before the fetch can include that build.
- **A frame that does not answer holds the navigation before its fetch** (`#11-frame-thread-wait-has-no-limit`). The spec's waits have no limit. On main the commit and the close already join every thread without a limit (`shutdown_all`); what is new is the wait before the fetch.
- **No listener in a frame thread waits for the content thread**, so the two cannot wait for each other. What such a thread is given (`make_out_of_process_entry` in `load.rs`), and how each part answers:
  - `IframeToBrowser`: three messages, none has an answer; the channel is unbounded, so a send does not wait.
  - The `send` of `WindowRoutes`: takes the lock of the parent's mailbox and pushes. The parent holds that lock only inside `register`, `disconnect_all` and `take` (`messages.rs`), never while it waits. `iframe_connection_check` reads a reference count.
  - The network: `NetworkHandle::disconnected`; its answer channel is closed, so a blocking fetch returns at once.
  - Cookies and web storage: none is given; the document uses its own memory. IndexedDB: a backend in the VM's own memory.
  - `transition_generation`: an atomic. The font database: process-wide locks held for a lookup, no script inside.
  - Workers of the frame: the window side has no blocking receive; `/usr/bin/grep -rnE 'fetch_blocking\(|recv_timeout|\.recv\(' crates/script/elidex-js/src` finds production code only in `worker_scope.rs`, `worker_thread.rs` and `sw_thread.rs`, which run in the worker's own thread. `new Worker` waits a bounded time for the broker, not for the content thread.
- **Messages that a thread sent before it ended.** The entry is out of the registry before `Unload` is sent, and `drain_frames` reads only the channels of registered entries, so a late `DisplayListReady`, `RequestFrame` or `DocumentLoaded` is dropped with the entry's channel. A `postMessage` of its `unload` listener to the parent is in the parent's mailbox: if the parent stays (the frame alone navigates) it is delivered in the next turn; if the parent is replaced, `disconnect_all` runs before the frames' `unload`, so it is not accepted.
- The thread's own `handle_navigate` (message `Navigate`; no production code sends it, `#11-oop-iframe-navigate-completeness`) calls `fire_beforeunload` before the build and `unload` before it replaces its pipeline.

### §5.3 A frame's navigation

At the base, `try_load_iframe_entity` unloads the old entry and then loads. The PR of `#11-navigation-no-content-answer-makes-a-document` lands before PR 2 and already puts `load_iframe` before the `unload`; PR 2 adds the ask and the messages of a thread. New order: ask, `load_iframe`, `unload` of the old entry, `register_iframe_entry` (which runs the new document's scripts). For an old entry in a thread that is `BeforeUnload` and its answer before `load_iframe`, then `Unload` and the join after it. `load_iframe` gives a document, an error document if the load fails, and then `unload` comes. It gives none for an answer with status 204 or 205: the old entry stays, without `unload`. `load_iframe` fetches and builds in one call, so the new document's sub-resources are fetched before the old one's `unload`; §8 lists it. F (`docs/plans/2026-12-window-load-waits.md`) moves this sequence into a queue. The program of `#11-parent-display-list-holds-child-lists` changes how a frame's list reaches the page, in the same registry and message enums. Whichever of F, that program and PR 2 lands later keeps this order.

### §5.4 What a listener queued for others

An `unload` listener can write to `localStorage`, post to a service worker, or start an IndexedDB version change. The VM queues these for the shell, and the old VM goes with its document. On main the only reader is the frame tick of `pump_turn`, which the old document never reaches again.

- PR 0 has already made the one function that takes and sends (§4); PR 1 gives it the place below.
- The queues: `take_pending_storage_changes`, `take_pending_idb_versionchange_requests` and `drain_sw_client_requests`, all of the top pipeline's runtime, read in `pump_turn` (`content/event_loop.rs`) and sent as `StorageChanged`, `IdbVersionChangeRequest` and the four service-worker messages. `git grep -n 'take_pending_storage_changes()' -- crates/shell` finds that one production reader.
- The point: in `unload`, after the event's flush and before `destroy`. `unload` returns what it took, as one `#[must_use]` value. The tick's block becomes a function that takes from the pipeline and sends; the caller of `unload` at P2 and at the close sends the returned value with the same sending half. So there is one sender and one set of takes.
- Nothing is sent twice: each queue is emptied by its take (`std::mem::take` in `effect_queues.rs` and `service_worker/mod.rs`), and after `unload` the VM is gone. What a `beforeunload` listener queued is taken by the tick if the document stays, or by `unload` if it is replaced.
- The disk: `flush_dirty` of `WebStorageManager` has one production call, in the same tick. After a commit the next tick flushes, since the manager belongs to `ContentState`. At the close there is no next tick, so the `Shutdown` arm and `App::close_documents` call it after `unload`. A second call finds no dirty origin.
- A frame's queues have no reader on main, and get none here; `#11-storage-broadcast-per-document-recipient` and `#11-oop-iframe-storage-broker` are about them.

## §6. A second navigation, and the canceled event

**Messages during the service-worker wait.** P1 comes before the wait, so the wait is part of the fetch, as in the spec.

| During the wait of N1 | Result |
|---|---|
| a navigation N2 | N2 asks again (the spec asks for each navigation), begins, and N1 no longer applies (`still_applies`): N1 ends without a fetch, a commit or `unload`. N2 commits its document or its error document: one `unload` |
| a fragment navigation | no events, no `begin`; N1 goes on |
| a same-document traversal | no events; it begins, so N1 no longer applies |
| `Shutdown` | asks, unloads, marks `Destroyed`; N1 reads the mark and returns |
| a message during a queued traversal | buffered by `dispatch_or_buffer_reentrant`, as today |

After the wait nothing handles a message until the commit, so the check before the fetch holds at P2.

**Navigations from inside a listener.** The VM only queues them.

- `location.*`: *navigate* step 10 returns, and it is before step 16, so `location.hash` too. `set_location` queues nothing.
- `window.open`: null at step 1, for every target. The step reads the event loop's level; in elidex only the document whose event is running can run script then, so that document's mark is the same fact.
- `location.reload()` and `history.*`: the spec has no such check for them, and this plan adds none. They stay queued in the document's VM. If the document stays (the navigation was superseded) they run in the next drain. If it is replaced, by a document or by an error document, they are lost with its VM (§8).
- **A listener that calls `location.reload()` in every `beforeunload`, with a server that does not answer, sends exactly one request.** The ask runs the listener once and queues one reload. The fetch fails. The commit of the error document destroys the VM that holds the queue. The error document has no listener. This holds from PR 0 on (E9). On main the same input sends two requests and keeps the page.
- The shell needs no check of its own: links and forms start from a user's input or a message, never inside a listener.

**The canceled event (on main since #1342).** By the spec the event does not stop anything by itself: step 6.4.2 sets "canceled" only if the user, asked, does not confirm. Step 6's last condition, "showing an unload prompt is unlikely to be annoying, deceptive, or pointless", leaves the decision to show to the user agent. elidex cannot show one, and has already decided so for *cannot show simple dialogs* (`window_dialogs.rs`), so the navigation or the close goes on. PR 1 keeps this: `fire_beforeunload` returns nothing.

**Which conditions belong where.** Sticky activation, the sandboxed modals flag and `returnValue` are read by step 6 only. Without a prompt they would be read and thrown away. They come with it, in PR 3: a prompt in the browser with an answer to the content thread; at most one for each check (`unloadPromptShown`); sticky activation on the Window entity beside `UserActivation`, carried over by *apply the history step* 14.12.2; `modals_allowed`; and a close that can be refused, which `shutdown` in `app/tab.rs` (send, then join) cannot express. PR 1 and PR 2 leave one place for the answer: the caller of `fire_beforeunload` at P1, in `Shutdown` and in `App::close_documents`.

**The event's type and `returnValue`.** The DOM lane's PR on Event attributes (its plan: `docs/plans/2026-12-event-attributes-umbrella.md`, on that lane's branch) makes the user agent's `beforeunload` a `BeforeUnloadEvent`: a marker `EventPayload::BeforeUnload` (NEW), made by that PR and carried by `DispatchEvent`, and `returnValue` held in the event's own record. That closes part (a) of `#11-beforeunload-event-object-and-prompt`. Whichever of PR 1 and that PR lands second keeps the marker at the firing site: `dispatch_unload_events` if PR 1 is second, `fire_beforeunload` if that PR is. PR 3 waits for that PR, not for the VM lane. PR 3 itself adds the way back: after the dispatch, the engine side of `elidex-js` writes the final `returnValue` into the payload of `DispatchEvent`, and `fire_beforeunload` reads the canceled flag and the payload. Writer and reader land together, because PR 3's decision is the only reader.

**Text of PR 2** says in one line: a frame that does not answer holds the navigation before its fetch (`#11-frame-thread-wait-has-no-limit`).

## §7. `#11-unload-fires-for-failed-navigation`, the new acceptance

A navigation whose fetch fails fires the old document's `unload` once, when the error document is committed. `unload` fires 0 times for a navigation that another one superseded. It fires 0 times for an answer that does not replace the document. PR 1 closes the slot by the structure: `unload` is fired at P2 and nowhere else, so it follows the commit. A2 and A4 show the first two. A16 shows the third for a scheme that makes no document, and `content/no_document_answer_tests.rs` for the statuses 204 and 205. elidex today replaces the document on a download (§8 item 3), so `unload` follows that commit; when its slot stops the commit, 0 follows with no change at P2, and its cells show it.

## §8. Known differences

1. No abort of the old document when a navigation begins (*navigate* 25.3, §7.5.11): its fetches go on until the commit, and a request that a `beforeunload` listener starts is not canceled. `#11-navigation-does-not-abort-old-document`.
2. The text of an error document names four kinds of failure only (§4); DNS and TLS are not told apart. If the failure comes after a redirect, the entry has the requested URL, not the last redirect's (*create navigation params by fetching* step 21.22): the loader does not report it. A navigation from an error document does not ask a service worker, because the check reads the current document's controller. A fragment typed on an error document (`/x` failed, then `/x#y`) loads `/x#y` again. By *navigate* step 16 it would be a fragment navigation, because the entry's URL matches. elidex classifies against the document's URL, which an error document does not have; and the same-document step sets the document's URL, from which the VM takes the origin, so the error document would get the origin of the URL that failed.
3. A download makes a document, so `unload` is fired. `#11-attachment-response-becomes-document`. P2 needs no change when it is fixed.
4. `javascript:` URLs are not run, at the top level and in a frame's `src` (`#11-javascript-url-navigation-not-run`).
5. `beforeunload` is a plain `Event` until the DOM lane's PR (`#11-beforeunload-event-object-and-prompt` (a)); no prompt until PR 3.
6. No `pagehide`, no change of visibility at the unload (`#11-pageshow-never-fired`).
7. `history.*`, `location.reload()` and `pushState` from inside a listener are lost when the document is replaced (`#11-session-history-task-queue-model`).
8. Scroll is captured before the events, not after `unload`.
9. A frame's new document fetches its sub-resources before the old one's `unload` (§5.3).
10. A frame's change of `src` in the fragment only loads the frame again, with events (`#11-iframe-fragment-navigation`). A frame cannot navigate itself (`#11-frame-cannot-navigate-itself`, right after PR 2).
11. If the browser's end of the channel closes without `Shutdown`, the documents are destroyed without events. The spec allows it: "User agents may destroy a top-level traversable at any time" (§7.3.1.6).
12. A frame's queued storage changes and service-worker messages have no reader (§5.4).
13. A URL with an external scheme leaves the page as it is, but nothing is handed to the system (`#11-external-scheme-not-handed-off`). `about:`, `blob:`, `data:` and `file:` documents are not loaded at the top level; the page stays, as on main (`#11-top-level-non-http-documents-not-loaded`). A new tab whose first URL makes no document has none, as on main.
14. A traversal whose target gives no document (status 204 or 205, or a scheme without one) leaves the cursor of the history where it was. In HTML the navigable keeps its active entry, but *apply the history step* step 20 moves the traversable's current step to the target. elidex has one index for both.

## §9. The PRs

This is an umbrella: at least five axes meet (the way a document ends; who holds the document: top, in-process, thread, app; a second navigation; once-only and teardown; the order of session history), and M=29.

| PR | Content | Main afterwards |
|---|---|---|
| 0 | the one maker in `pipeline/`; the commit tail for both kinds of document in both drivers; the first load; the entry's URL as the source of the URL shown and of a reload; the outcome "no document"; the text and the marker of an error document; the queues handed on. Slot `#11-failed-top-level-navigation-keeps-old-document` (L3, 2027-01-15) | a failed load shows an error document from every entry; `unload` where today's callers fire it |
| 1 | the components, the three functions, P1, P2, close, the end of the loop, app mode, the refused navigations, the effects of §5.4. `unload_iframe_handle` calls `fire_beforeunload` and `unload` for an in-process frame, so a frame's events are what they are today | the top document follows §1.1; frames as before, but unloaded before their parent |
| 2 | removal without events, a frame's commit, the ask over frames, tree order, the thread messages | all rows of §1.1 whose "By" is a PR |
| 3 | the prompt (§6): flags and `returnValue` read in `fire_beforeunload`; its own plan, `docs/plans/2026-12-beforeunload-prompt.md`: three PRs, 3a → 3b → 3c, and its edges to other programs | a user can hold a navigation or a close |

PR 0 is first because PR 1 otherwise adds a state main does not have: with the old document kept after a failure, a reload queued in `beforeunload` would ask again in every turn. PR 1 and PR 2 are not one PR: PR 2 has its own axes (threads, waits, connection of frames) and is reviewed against `content/iframe/`, which PR 1 leaves alone but for the calls in `unload_iframe_handle`.

**Order:** PR 0 → PR 1 → the small PR of `#11-navigation-no-content-answer-makes-a-document` → PR 2 → the small PR of `#11-frame-cannot-navigate-itself` → the plan of `#11-parent-display-list-holds-child-lists` and F. PR 2 settles the registry's order, the thread messages and the order of a frame's commit, which both build on. PR 3 holds up none of them. `#11-unload-fires-for-failed-navigation` is due 2027-01-15 with PR 1; the PM hears some days ahead if it slips.

**PR 3's plan names tests for both halves of step 6's fourth condition** (HTML §7.4.2.4, *steps to fire beforeunload*): the event was canceled (`eventFiringResult` is false), and `returnValue` is not the empty string. Each alone, with the other conditions true, shows the prompt; neither shows none.

**Commits, PR 0:** (1) `refactor(shell)`: `error_document` moves to `pipeline/error_document.rs`, no change of behaviour; (2) `feat(shell)`: its text and its marker, `LoadFailure`; frames show the text from here on; (3) `fix(navigation)`: the outcome "no document", the commit tail for an error document in the content thread, the entry's URL, the reload, the queues, with the tests of §4 that change; (4) `fix(navigation)`: what is not saved for an error document: the scroll of its entry and the visit; (5) `fix(navigation)`: the first load; (6) `fix(shell)`: app mode. **PR 1:** (1) `refactor(shell)`: `document_end.rs`, `teardown_document` private, `Destroyed`, the end of the loop; (2) `refactor(shell)`: `shutdown_requested` → `is_destroyed`; (3) `fix(navigation)`: P1, P2, close, app mode, callers; (4) `fix(shell)`: the effects of §5.4; (5) `fix(vm)`: `Unloading` read by `set_location` and `window.open`. **PR 2:** (1) removal is a destroy; (2) the frame's commit; (3) order and ask over frames; (4) the threads.

**Risks.**

- PR 0 changes what many tests mean by a failed load (§4). The risk is a test that goes green for a new reason. Each changed test states its new expected value in its doc comment, and E1 to E14 hold the new contract.
- PR 0 and PR 1 both edit the tail of `handle_navigate`. PR 1 is cut after PR 0 lands, not beside it.
- The DOM lane's PR and PR 1 both touch the firing site of `beforeunload`. The rule above says who keeps the marker.
- F and the display-list program edit `content/iframe/` with PR 2. The order above and §5.3 say who keeps the frame's sequence.
- A real frame thread that is slow makes B9 depend on time. The cell waits on the thread's own signals, not on a clock.

## §10. Cells

Unless said, the page is loaded with `handle_navigate`, and its listeners append to `localStorage` of its origin. The log is read from the store of that origin in `ContentState`'s `web_storage`, because an error document has no storage of its own. "No answer" is the test network that never answers. `sent_requests` is in `net_test_support.rs`.

**PR 0.**

| Cell | Input | Expected | On main | Mutants it kills |
|---|---|---|---|---|
| E1 | each of: address bar, link, form GET, form POST, `location.href`, `assign`, `replace`, `location.reload()`, reload message, `history.back()`, back message; no answer | the current document is an error document: no URL, marked, its body one text node that names the kind and the host, its origin as the frame cells of `iframe_error_document_tests.rs` expect; history, URL sent and cursor as the table of §4; `NavigationFailed` once; `handle_navigate` returns `true` | red: the old document stays | the `Err` arm returns without a commit; a reload pushes; the entry's URL is read from the pipeline (no entry); `NavigationFailed` is not sent, or twice |
| E2 | address bar to `/x`, no answer; then the network answers; reload message | one request for `/x`; the document of `/x` is current; the history has the same length | red: nothing is requested for `/x` | the reload reads the pipeline's URL; the reload adds an entry |
| E3 | a link fails; back message; forward message | back fetches the first page again and commits it; forward requests the failed URL again | red: no entry to go back from | the error entry shares the old document's identity (a same-document step, no fetch) |
| E4 | the first load of a tab, no answer | the thread runs; an error document; one entry with the requested URL; `NavigationFailed` once; `Shutdown` ends the thread | red: no document, the thread has ended | `load_initial_document` still returns `None` |
| E5 | a reload waits for the service worker; an address-bar navigation N2 arrives, no answer | one error document, for N2; one `NavigationFailed`, with N2's URL; no request for the reload | red: the old document stays | the superseded navigation also commits an error document; the check of `still_applies` after the fetch |
| E6 | an answer with status 404 and a body | its body is the document | guard | every status but 2xx is a failure |
| E7 | app mode: `navigate` fails; `traverse_to` (new document) fails; chrome reload after a failure, with an answer; the pipeline had a `broker_keepalive` | as E1 to E3; the chrome's URL is the entry's | red | one of the three app paths keeps the old pipeline; `chrome.set_url` is skipped without a pipeline URL; the `broker_keepalive` is dropped |
| E8 | a frame whose load fails, in-process and in a thread; a frame whose answer refuses framing | the document, URL and origin as today (`iframe_error_document_tests.rs`), with the text of its kind; one line for `git grep -n 'pub(crate) fn error_document' -- crates/shell` | red for the text, guard for the rest | a second maker; the move changes the frame's facts; one text for all kinds |
| E10 | content thread and app mode: typed `javascript:0`; a link to `mailto:x`, `tel:1`, `blob:…`, `data:text/html,x`, `about:blank`; a link to `foo:x` | the first two groups: no request, no commit, no `NavigationFailed`, the page, its script state and the history as before. `foo:x`: an error document, one entry | page: guard; `NavigationFailed`: red; `foo:x`: red | either arm does not ask `nav_scheme_allowed`; a scheme missing from the function; "no document" sends `NavigationFailed` or adds an entry; every unknown scheme is "no document" |
| E11 | scroll `/a` to 500; a reload fails; a reload answers. The same with back to `/a` failing, then a reload. Both drivers | the page is at 500 | first: guard (main keeps the old page); second: red (main stays on the other page) | the capture runs for an error document |
| E12 | a click listener sets a `localStorage` key and its link's load fails | one `StorageChanged` on the channel; the key is in the store | guard | the tail does not hand the queues on; both the tick and the tail send |
| E13 | the browser gets the notifications of a loaded page, of a failed load, of another loaded page | `record_visit` twice, for the loaded ones; the tab's origin is set, `None`, set; the URL shown is each one's | red: nothing is sent for the second | the visit is recorded for an error document; the old origin is kept |
| E14 | a failed load of `http://a&lt;b&gt;.example/<b>x` (the coder checks that `url::Url` accepts the host; if not, the cell calls the maker with that host) | the body is one text node whose text has `a&lt;b&gt;.example` unchanged; the path is not in it | red | the text is built as HTML; the whole URL is shown |
| E9 | the `beforeunload` listener calls `location.reload()` every time; no answer; address bar, then three drains; the same with the reload message | exactly one request; the error document is current; `NavigationFailed` once; the log has one `beforeunload` | red: two requests, and the page stays | the error document is not committed; the queued request is carried to the new pipeline |

**PR 1.**

| Cell | Input | Expected | On main | Mutants it kills |
|---|---|---|---|---|
| A1 | each of: link, form GET, form POST, `location.href`, `assign`, `replace`, `location.reload()`, `history.go(0)`, `history.back()`; address bar, reload, back, forward messages | `beforeunload,unload` | red for the first nine; guard for the last four | no ask at P1; no `unload` at P2; one caller keeps its call (a second `beforeunload`) |
| A2 | address bar, link, reload, back; no answer | `beforeunload,unload`, each once; the error document is current | red: no error document; the link logs nothing. After PR 0: the link logs nothing, the others log `unload` before the request | `unload` only for a loaded document; `unload` before the fetch and again at the commit |
| A3 | a link to `/next`, whose page has a style sheet `/s.css`; the `unload` listener calls `fetch('/u')`, the `beforeunload` listener `fetch('/b')` | requests `/b`, `/next`, `/u`, `/s.css` | red | `unload` before the fetch; after `publish_document`; the ask after the fetch |
| A4 | reload waits for the service worker; back (same origin) commits | `beforeunload,beforeunload,unload` | red: `unload` twice | `unload` at the start; the superseded navigation unloads |
| A5 | reload waits; `Shutdown` arrives | `beforeunload,beforeunload,unload`; no request is sent | red: `unload` twice | `Destroyed` not set; not read after the wait |
| A6 | `Shutdown` with a same-origin `srcdoc` frame, both log `unload` with their name | the frame, then the top document | red | the document first |
| A7 | `beforeunload` calls `preventDefault()`; address bar, reload, back, `Shutdown` | the new document is current; for `Shutdown`, `handle_message` returns false | guard (#1342) | the cancel is obeyed, at P1 or in `Shutdown` |
| A8a | one pipeline, `fire_beforeunload`: a listener that sets `location.href='/x'`; separately `location.hash='y'`; the same two in an `unload` listener with `fire_unload` | `take_pending_navigation()` is `None`, for each | red with today's `dispatch_unload_events`: the request is there | no check in `set_location`; the check after step 16; only `beforeunload` sets the mark |
| A8b | a listener of either event, run by `fire_beforeunload` and by `fire_unload`: `r = window.open('https://[')`, and `window.open('/p')` | `r === null`, no exception; no open is queued | red | the check in `window.open` after the URL is parsed; no check |
| A8c | one pipeline: `fire_beforeunload`, then `location.href='/z'` and a drain | `/z` is requested | — (NEW function) | the mark is not removed |
| A9 | E9 with the entries that fire no `beforeunload` before PR 1: a link, and `location.reload()` from a timer | exactly one request for each trigger | guard on main (the listener never runs); red on a PR 1 without PR 0 | the check also in `native_location_reload`; a queued reload outlives the commit |
| A10 | `#frag` typed; same-document back; `pushState`; `javascript:0` typed; a link to `javascript:0` | an empty log | red for the typed `javascript:0` only | the ask before a same-document exit |
| A11 | one pipeline, log on its `<body>`: (a) `unload`, `unload`, `fire_beforeunload`; (b) `destroy`, `unload` | (a) `unload` once; (b) nothing | — (NEW functions) | either function ignores `Destroyed`; `destroy` fires |
| A12 | app mode, with a `WebStorageManager` on a temporary directory in place of the default profile: `navigate`, `traverse_to` (new document), a failed `navigate`; the window's close; a drop without a close | `beforeunload,unload`, three times; `beforeunload,unload`, and a `localStorage` key that the `unload` listener set is on the disk; nothing, and the document is `Destroyed` | red | the call is missing in `navigate`, in `traverse_to`, in `load_url_into_pipeline`, in the close; `Drop` runs page script |
| A13 | the browser's end of the channel is dropped while the page has an open socket | an empty log; the socket gets a close (`drain_recorded_outgoing`); the top document is `Destroyed` when `run_event_loop` returns | red: the document is only dropped | no `destroy` after the loop; the events fire there |
| A14 | the `unload` listener sets a `localStorage` key and posts to its service worker; (a) a link commits; (b) `Shutdown` | (a), (b) one `StorageChanged` and one `SwPostMessage` on the channel, each once; (b) the key is on the disk when the thread has ended. A `beforeunload` listener that sets a key, with a superseded navigation: one `StorageChanged`, from the tick | red: none of the messages; (b) nothing on the disk | the take after `destroy`; the returned effects are dropped; no flush at the close; the tick and `unload` both send |
| A15 | the reload is superseded by a same-document back during the wait (`a_same_document_back_during_a_reload_stops_the_reload`) | the reload commits nothing; one `beforeunload`, no `unload` | guard | P1 puts `begin` after both same-document exits |
| A16 | a link to `mailto:x`; then a normal link | the log is `beforeunload`, the page and its script state live, nothing is requested; then `beforeunload,unload` | red: nothing is logged | "no document" is decided before the ask; it runs `unload` |

**PR 2.**

| Cell | Input | Expected | On main | Mutants it kills |
|---|---|---|---|---|
| B1 | an in-process frame is removed | nothing; its open socket gets a close (`drain_recorded_outgoing`) | red | removal unloads; removal only drops |
| B2 | an in-process frame's `src` changes; its listeners call `fetch('/b')` and `fetch('/u')`; the new page's script calls `fetch('/n')`. The same with a new `src` that does not answer | `/b`, the new `src`, `/u`, `/n`; without an answer `/b`, the new `src`, `/u`, and an error document | red: `/u` before the new `src` | `unload` before the load; `unload` after the entry is registered; no `unload` for an error document |
| B2t | the page and the new `src` come from a loopback server that writes each request to a log it shares with the stub. The old entry is a thread (a stub that writes its messages to that log); its element's `src` changes | the stub sees `BeforeUnload` and answers before the request for the new `src`; it sees `Unload`, not `Shutdown`, after that request and before `/n`, which the new page's initial script requests | red: `Shutdown` only, before the request | `Shutdown` in place of `Unload`; no `BeforeUnload` before `load_iframe` |
| B3 | eight frames, one inserted later before the others; one frame's `beforeunload` calls `preventDefault()`; address bar; then the same with reload | address bar: `beforeunload` top, then all eight in tree order; reload: top only. Both: `unload` in tree order, then top | red | hash order; insertion order; the frames asked for a reload; not asked for a navigation; the ask ends at the canceling frame; the document unloaded first |
| B4 | the top `beforeunload` listener removes a frame: (a) in-process; (b) a stub thread | (a) that frame logs nothing; (b) the stub sees no `BeforeUnload` and no `Unload`, only `Shutdown` | red: (a) it logs both | the connection is not checked; the threads are sent to before the document's own event |
| B5 | a real frame thread, posts read with `capture_routes`: (a) `BeforeUnload`; (b) `Unload`; (c) `Shutdown` | (a) one post, then the answer, and the thread lives; (b) one post, the thread ends; (c) no post, the thread ends | (c) guard, others NEW | the answer before the event; `Shutdown` fires; `Unload` only breaks the loop |
| B6 | a stub thread in the registry waits 50 ms after each message. The page is controlled by a service worker, and the stub holds the browser's end of the content channel. (a) address bar; (b) `Shutdown` | (a) no `SwFetchRequest` has come when the stub answers `BeforeUnload`; (a), (b) when it has finished `Unload`, the shared log has no `unload` of the top document, and the stub has finished before the call returns | red | no wait for the answer; no join; the document first |
| B7 | a stub thread ends without an answer | the navigation commits | — (NEW message) | the closed channel is an error, or a wait without end |
| B8 | the thread's `handle_navigate` is called | posts of `beforeunload`, then `unload` | red | one of the two calls is missing |
| B9 | a real frame thread whose initial script runs a long loop, then posts "ready"; the parent navigates at once, to the loopback server of B2t, whose log also takes the posts | the thread's `beforeunload` post comes after "ready" and before the parent's request; the navigation commits | red: no `beforeunload` post | a timeout that gives up on a busy thread; the ask is skipped for a thread that is still building |

Not testable in PR 1: the order of `begin` and the ask for a navigation to a new document (steps 21 / 25.1 against 5 / 8.4), because without a refusal both orders give the same result. PR 3 brings the cells.

Other cells that change in PR 1: the two `HOLE` cells of `content_history_pump_turn_tests.rs` and those of `content_history_phase_sep_tests.rs` that set or read `shutdown_requested`; the cell of `content_event_path_window_tests.rs` that calls `dispatch_unload_events` for the target override, which moves to `unload`; `teardown_document_is_idempotent` and `rescan_remove_unloads_registered_iframe_through_teardown_chokepoint` (`content/iframe/lifecycle/tests.rs`), which move to `destroy`.

## §11. File lengths and checks

- PR 0: `content/navigation.rs` 866, `content/mod.rs` 859, `content/message_dispatch.rs` 516, `app/navigation.rs` 724, `content/iframe/load.rs` 806 (shrinks), `content/iframe/thread.rs` 325, `pipeline.rs` 763 (one `mod` line), `document_activation.rs` 191; tests `content_history_drain_tests.rs` 538, `app_history_drain_tests.rs` 337, `app_turn_completion_tests.rs` 699. PR 1 and PR 2 add: `content/event_loop.rs` 847, `lib.rs` 910 (shrinks), `app/mod.rs` 947, `content/iframe/lifecycle.rs` 488, `crates/core/elidex-ecs/src/dom/mod.rs` 957 (one `mod` line), `content_redirect_commit_tests.rs` 864, `content_history_phase_sep_tests.rs` 889. None passes 1000, so no split comes first. `content/navigation.rs` and `app/mod.rs` are near it: the commit tail of PR 0 is one function for both kinds of document, not a second copy, and the new cells go in new files: `content_error_document_tests.rs` (NEW), `content_unload_tests.rs` (NEW), `app_unload_tests.rs` (NEW), `content/iframe_unload_tests.rs` (NEW).
- `cargo test -p elidex-ecs -p elidex-js -p elidex-shell --all-features`, `mise run lint`, `mise run check-default`, `mise run trip-wires`, `mise run doc`.
- After PR 0, `git grep -nw error_document -- crates/shell/elidex-shell/src/content/iframe/load.rs` finds calls only, no definition. After PR 1, `git grep -nw -e dispatch_unload_events -e shutdown_requested -e end_ongoing_navigation -- crates` finds nothing, and `git grep -nF 'teardown_document(' -- crates/shell` finds code only in `document_end.rs`. Control: the same commands find hits at the base.
- Navigation is not one of the listed hot paths, so there is no speed table.
