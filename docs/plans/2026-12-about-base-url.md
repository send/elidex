# The about base URL, and the API base URL of an `about:` document (PR a)

- Lane: DOM/form (L3). PR a of `docs/plans/2026-12-document-base-url-umbrella.md` (program `#11-document-base-url`). One PR (§9).
- Base for code cites: `72668770f`. Everything here was read, not run. Shell paths without a prefix are under `crates/shell/elidex-shell/src/`; VM paths without a prefix are under `crates/script/elidex-js/src/vm/`.
- Closes no slot. `srcdoc` frames are PR b's (`docs/plans/2026-12-frame-document-url.md`); this PR does not touch them.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| A1 | The about base URL is a component on the Document, `AboutBaseUrl` (NEW). | HTML §3.1.1: it is a field of the Document. CLAUDE.md, side-store rule: `url::Url` is `Send + Sync` and holds no VM handle. |
| A2 | It is a snapshot of the creator's document base URL, read once when the frame's navigation starts. It is not a link to the creator. | HTML §7.4.2.2 *navigate* 6.4 and 25.5.2; §7.3.2.1 *create a new browsing context and document* 5.2 and 15. |
| A3 | `document_base_url` stays the one reader of the document base URL. Its fallback becomes a function, `fallback_base_url` (NEW). | HTML §2.4.3. |
| A4 | Every place in a Window realm of the VM that parses a relative URL calls one function, `api_base_url` (NEW). | HTML §7.2.2.6: the API base URL of a Window's settings object is the base URL of its Document. CLAUDE.md, "One issue, one way". |
| A5 | In a document without an about base URL, `api_base_url` returns the frozen URL of its first `base` element, unless that is an `about:` URL; then the document's URL. | HTML §2.4.3 document base URL 1. With an absolute `href` the frozen URL is already right; with a relative one it is not until PR c2 (umbrella §4, second branch), so the document's URL answers, as on main. |
| A6 | What a document hands to a frame it makes is `api_base_url` of itself. | *navigate* 6.4 asks for the document base URL. One function for both, so that a document and its frame cannot disagree. |
| A7 | A check that compares origins takes the document's origin, never the origin of a base URL. | HTML §8.1.4.2 *fetch a classic worker script* 1: mode "same-origin"; the request's origin is its client's. Service Workers §3.4.4 step 6: the client's origin. |
| A8 | The about base URL does not depend on the frame's sandboxing flags. | *navigate* 6.4 reads the source document's document base URL as it is, and 25.5.2 stores it beside the origin of 25.5.1. |
| A9 | A frame's origin does not change. It is installed, never computed from a URL. | HTML §7.3.2.1 *determine the origin*; `prepare_script_runtime` (`pipeline.rs`). |

## §1. The kinds of frame after this PR

| Frame | URL | About base URL | `baseURI` and relative URLs |
|---|---|---|---|
| no `src`; `src=""`; `src` that does not parse | `about:blank` | the creator's base (A2, A6) | on that base; a `base` element in the frame acts on all of them |
| `src="about:blank"`, also with a query or a fragment | as written | the same | the same |
| the initial `about:blank` before a navigation | `about:blank` | the same | the same |
| any of these with `sandbox` without `allow-same-origin`, or `credentialless` | as above | as above (A8) | as above; the origin is opaque |
| `srcdoc` | not touched | none | not touched (PR b) |
| a URL, in the content thread or in a thread | the response's URL | none | not touched |
| an error document | none | none | no script runs in it |

- The creator is the frame's parent. *Navigate* names the source document; a named target is navigated by the top document only (`navigate_iframe`, `content/iframe/lifecycle.rs`), and frames in frames are not loaded (`#11-nested-iframe-loading`), so the two are the same document today.
- A creator whose base changes later changes nothing in the frame. A new load of the frame takes a new snapshot.

## §2. Invariants

- I-1: `AboutBaseUrl` is on a Document only if its URL matches `about:blank` or is `about:srcdoc`. It gets there in two ways: the frame's build writes it, and a clone copies it. So *fallback base URL* step 1 is a test for the component.
- I-2: I-1 holds for the life of the Document. The *URL and history update steps* (HTML §7.4.4) can change only the fragment of such a URL (§7.2.5, *can have its URL rewritten* 5).
- I-3: the frame's build writes `AboutBaseUrl` once, before the first script of the document and before any `base` element of it has a frozen URL. It never changes.
- I-4: a frame's origin does not depend on its URL or on its base URL (A9).
- I-5: a check that compares origins takes the document's origin (A7).
- I-6: a Document without `AboutBaseUrl` keeps the answer of every reader, except where A5 or I-5 says otherwise.
- I-7: a reader of the document's URL (not of a base) is not moved: `location`'s getters, `document.URL`, `document.cookie`, the rewrite check of `pushState`, the `url` of a storage event, the URL of a `DOMParser` document.

| Pair | Where they cross | Answer |
|---|---|---|
| I-1 × I-2 | a script in the frame calls `pushState` | only the fragment can change; the component stays valid (cell a11) |
| I-1 × I-6 | `srcdoc` documents in this PR | they are PR b's: they get no component here (cell a17) |
| I-1 × clone | a cloned `about:blank` Document | the copy has the component and the same base (cell a15) |
| I-3 × creator's `pushState` | the creator's URL changes after the snapshot | the frame keeps its base (cells a5, a6) |
| I-3 × the old document's events | a listener of the frame's old document runs after the navigation started | the snapshot is read before any of them (cell a7) |
| I-3 × a lazy frame | the navigation starts when the frame is resumed | the snapshot is read then (cell a8) |
| I-3 × `base` in the frame | the frame's `base` is frozen against the fallback | the fallback exists before the first freeze (cell a2) |
| I-4 × opaque origin | a sandboxed frame has the creator's base | both hold (A8; cell a4) |
| I-5 × `base` naming another origin | the worker's script URL and `getRegistration`'s argument are parsed on the base | the origin is a separate argument (cells a12, a19) |
| I-5 × I-6 | a document loaded from a URL whose origin is opaque | the check takes the opaque origin (cell a12, last input) |
| I-6 × A6 | a creator loaded from a URL, with a `base` element | its own readers and its frame get the same value (cells a9, a10, a14) |
| I-7 × A4 | `pushState` parses on the base and checks against the URL | two arguments (cell a11) |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.4.3 Document base URLs | document base URL 1, 3 | first `base` with `href`; fallback | `document_base_url` | ✗ (2: nothing sets an override) | yes |
| WHATWG HTML §2.4.3 Document base URLs | fallback base URL 1, 2 | about base URL; document's URL | `fallback_base_url` (NEW) | ✗ (2: PR c2) | no |
| WHATWG HTML §2.4.2 Parsing URLs | encoding-parse a URL 4 | a Document; a settings object | `api_base_url` (NEW) | ✗ (1–3, the encoding: PR f) | yes |
| WHATWG HTML §3.1.1 The Document object | about base URL; cloning steps | null; set; copied | `AboutBaseUrl` (NEW), `clone_node_shallow` | ✓ | no |
| WHATWG HTML §4.2.3 The base element | set the frozen base URL 1, 3 | parsed; fallback | `BaseUrlMaintainer`, all arms | ✗ (the check of 3 and the times: PR e, PR c1) | yes |
| WHATWG HTML §4.8.5 The iframe element | process the iframe attributes 2.1, 2.3, 2.7; shared attribute processing steps 2.1 | `src` parsed; `about:blank`; navigate | `IframeSource::from_attributes`, `load_iframe` | ✗ (1.3, `srcdoc`: PR b) | yes |
| WHATWG HTML §7.3.2.1 Creating browsing contexts | create 5.2, 15 | the initial `about:blank` | `try_load_iframe_entity` | ✗ (creator without embedder: §8) | no |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 6.4, 25.5.2 | a URL that matches `about:blank` | `try_load_iframe_entity`, `build_load_context` | ✗ (`about:srcdoc`: PR b) | no |
| WHATWG HTML §7.2.2.6 Script settings for Window objects | the API base URL | a Window | `VmInner::api_base_url` (NEW) | ✗ (a relative `base` in a document from a URL: A5) | yes |
| WHATWG HTML §7.2.4 The Location interface | `href` setter 2; `assign`, `replace` | relative input | `resolve_url` (`host/location.rs`) | ✓ | yes |
| WHATWG HTML §7.2.2.1 Opening and closing windows | window open steps 4.1 | relative input | the same `resolve_url` | ✓ | yes |
| WHATWG HTML §7.2.5 The History interface | shared push/replace 5.1, 5.3 | parse on the base; rewrite check on the URL | `host/history.rs` | ✓ | yes |
| WHATWG HTML §9.2.2 The EventSource interface | constructor 3, 4 | relative input | `host/event_source.rs` | ✓ | yes |
| WHATWG HTML §10.2.6.3 Dedicated workers and the Worker interface | constructor 3, 4 | relative input | `host/worker.rs` | ✗ (the failure is thrown, not an event: §8) | yes |
| WHATWG HTML §8.1.4.2 Fetching scripts | fetch a classic worker script 1 | same-origin mode | `resolve_worker_script_url` | ✓ | yes |
| WHATWG Fetch §5.4 Request class | constructor 3, 5.1 | relative input | `parse_url` (`host/request_response/mod.rs`) | ✓ | yes |
| WHATWG Fetch §5.5 Response class | `redirect` 1 | relative input | the same `parse_url` | ✓ | yes |
| Service Workers §3.4.3 register(scriptURL, options) | 4, 6, 7 | script and scope on the base; the client's creation URL | `host/service_worker/container.rs` | ✓ | yes |
| Service Workers §3.4.4 getRegistration(clientURL) | 3 to 6 | relative input; failure; fragment; origin | the same file | ✓ | yes |

**Breadth**: K=3, M=19. One PR: the rows are one function and its callers.

### §3.1 User-input touch audit

- `src`, `base href` and the arguments of the URL-taking APIs come from the page. They reach the same parser as on main; only the base changes.
- A URL that comes out of a relative input goes through the same checks as an absolute one. Where a check used the base as its second operand, it now takes the document's origin or URL (I-5, I-7): the worker's script URL, the rewrite check of `pushState`, the validation of `register`, the origin check of `getRegistration`.
- The about base URL is a value of the creator. It reaches the frame whatever the frame's sandboxing flags are (A8).

## §4. Where things live

### §4.1 Layering

| Fact or reader | Site | Engine-independent function | Crate |
|---|---|---|---|
| `AboutBaseUrl(Url)` (NEW) | — | the component, beside `DocumentBaseUrl` | `elidex-ecs`, `components.rs` |
| its writer | `prepare_script_runtime` (`pipeline.rs`), where it installs the frame's origin | `set_about_base_url` (NEW): inserts the component, then runs `initialize_base_url_for_document` | `elidex-dom-api`, `element/document_base.rs` |
| its copy | `clone_node_shallow` | the row in the policy table of `dom/tree_clone.rs` | `elidex-ecs` |
| the fallback | the bind (`initialize_from_tree`), the three arms of `handle` of `BaseUrlMaintainer`, the `base` arm of `effective_base_url` (`element/href_accessor.rs`) | `fallback_base_url(dom, doc)` (NEW): `AboutBaseUrl`, or `about:blank` | `elidex-dom-api` |
| the API base URL | `VmInner::api_base_url` (NEW, `host/navigation.rs`), called by the seven sites of §5 | `api_base_url(dom, doc, document_url)` (NEW): `document_base_url` if the Document has `AboutBaseUrl` or if that is not an `about:` URL, else `document_url` | `elidex-dom-api` |
| what a creator hands down | `PipelineResult::api_base_url` (NEW), called by `try_load_iframe_entity` | the same function | `elidex-dom-api` |
| the origin of the worker's script check | `host/worker.rs` passes `document_origin()` | `resolve_worker_script_url(base, origin, url_str)` | `elidex-api-workers`, `validate.rs` |
| the origin check of `getRegistration` | `get_registration_outcome` (`host/service_worker/container.rs`) passes `document_origin()` | a function beside `validate_registration` (NEW), which has the same rule for `register` | `elidex-api-sw`, `security.rs` |

- `VmInner::api_base_url` returns `current_url` in a worker and with no document bound, as today (umbrella §4, fifth branch).
- A cloned Document has no `DocumentBaseUrl` (the policy table), so `document_base_url` answers a Document without it with `fallback_base_url`, not with `about:blank`.
- Idiom: a field of the Document object → a component on the Document entity. A snapshot taken by an algorithm → a value written once into that component.

### §4.2 When the snapshot is read

- `try_load_iframe_entity` (`content/iframe/lifecycle.rs`) reads the creator's `api_base_url` once at its start. That is before the frame's old document is unloaded.
- The same value parses the frame's `src` (`IframeSource::from_attributes`) and goes into `IframeLoadContext` as `creator_base_url` (NEW field). Both calls of `build_load_context` take it as an argument, so neither reads the parent's URL for it.
- `load_iframe` passes it on in `PreEvalFrameState`, which gains `about_base_url: Option<url::Url>`. Only the `Blank` arm passes `Some`; the initial `about:blank` goes through that arm. The `Srcdoc` arm, the frames loaded from a URL and the error document pass `None`.
- A lazy frame calls `try_load_iframe_entity` again when it resumes; its navigation starts then.
- The URL argument of `api_base_url` in the shell is the VM's (`runtime.current_url()`), as the frame's `src` uses today: a script's `pushState` changes it at once.

## §5. Census: the document's URL used as a base

`git grep -nP '^(?!\s*//).*navigation\.current_url' -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests'` has 30 lines at `3a0da18bf`; 3 are in test modules (`tests_engine_s1b.rs`, `host/fetch_tick.rs`). Of the other 27, seven read a base:

| Site | Use | This PR |
|---|---|---|
| `host/location.rs`, `resolve_url` | `href`, `assign`, `replace`, and `window.open` through `host/window_dialogs.rs` | moves |
| `host/history.rs`, push and replace | the URL argument | moves; the rewrite check keeps the URL |
| `host/event_source.rs`, constructor | the URL argument | moves |
| `host/request_response/mod.rs`, `parse_url` | `fetch`, `Request`, `Response.redirect`, the cache API | moves; in a worker the same value as today |
| `host/worker.rs`, constructor | the script URL | moves, with I-5 |
| `host/service_worker/container.rs`, `register` | script and scope | moves; `validate_registration` keeps the document's URL as its third argument |
| `host/service_worker/container.rs`, `getRegistration` | the client URL | moves, with I-5 (steps 5 and 6) |

The other 20 lines: the URL itself (`host/document_accessors.rs`, `host/location.rs` getters and component setters, `host/history.rs`, `host/storage.rs`, `host/dom_parser.rs`, `host/service_worker/deliver.rs`, `engine.rs`), the origin source (`host/navigation.rs`), the referrer source and the secure-context flag (`host/fetch/dispatch.rs`, `host/worker.rs`: PR b), and the service worker's seed (`sw_thread.rs`: PR g, PR h).

| Not moved | Why | Receiver |
|---|---|---|
| `host/websocket.rs`: takes absolute URLs only | a reader of the program | PR w (Window), PR g (worker) |
| `host/worker_scope.rs`, `importScripts` | a worker | PR g |
| `content/link_nav.rs`, `content/form_input.rs`, `content/navigation.rs`, `content/drain_host.rs`, `app/navigation.rs`, `app/events.rs`, `app/drain_host/host.rs` (`resolve_nav_url`) | they serve the top document, which has no about base URL | PR d |
| `crates/shell/elidex-navigation/src/loader.rs` | it runs only for documents loaded from a URL | PR d |
| `document.baseURI`, `Node.baseURI`, the `href` of `a`, `area` and `base` | they read `document_base_url` already; `fallback_base_url` is their only change | — |

## §6. Order, and what is handed over

- **`docs/plans/2026-12-window-load-waits.md`, PR F.** `Queued(params)` of `FrameNavigation` must carry what this PR reads at the start of a navigation: the creator's base, and the source parsed with it. F also parses a lazy frame's `src` when it is set (its §6, row F); that ends the first difference of §8.
- **`docs/plans/2026-12-unload-at-commit.md`, PR 2.** It changes the order inside `try_load_iframe_entity` (ask, load, unload of the old entry). The snapshot stays the first read of the function, before the ask. Whichever of the two PRs lands later keeps both.
- **`#11-frame-cannot-navigate-itself`.** `location.href`, `assign` and `replace` in an `about:blank` frame resolve on the base from this PR on, but the shell takes no navigation request from a frame. That PR's plan takes the cell: a relative `location.href` in an `about:blank` frame navigates the frame to the URL on its base.

## §7. Cells

The parent is `https://parent.example/dir/page?q#f` unless the cell says otherwise. A frame's script is evaluated in the frame's pipeline and writes its result into an attribute, which the test reads with `probe_attr`; or the test reads the recorded requests (`sent_requests`).

| Cell | Input | Expected | Mutants it kills |
|---|---|---|---|
| a1 | a frame with no `src`, and one with `src="about:blank"`: `document.baseURI`; `a.href` of `x`; `fetch('x')`; `new Request('x').url`; `Response.redirect('x')`; `new EventSource('x').url` | the parent's URL; the rest on `https://parent.example/dir/` | the `Blank` arm does not write the component; it is written after the scripts; one reader stays on `current_url` |
| a2 | a1's frame; its script inserts `<base href="sub/">`: `baseURI`, `fetch('x')`, `base.href` | `…/dir/sub/`, `…/dir/sub/x`, `…/dir/sub/` | `api_base_url` returns `AboutBaseUrl`; the freeze uses `about:blank` |
| a3 | a2, then remove the `base`; insert `<base href="other/">`; set its `href` to `third/` | the parent's URL; `…/dir/other/`; `…/dir/third/` | one arm of the maintainer keeps the constant |
| a4 | a1 with `sandbox="allow-scripts"`, and with `credentialless` | the same values; `runtime.origin()` is opaque | the base is dropped with the origin; the origin is computed from a URL |
| a5 | the parent calls `pushState(null, '', '/new/p')`, then inserts a frame with no `src` | its `baseURI` is `https://parent.example/new/p` | the snapshot reads the shell's `pipeline.url` |
| a6 | a frame with no `src`; in a later task the parent calls `pushState(null, '', '/new/p')`; then `fetch('x')` in the frame | on `/dir/` | a live link to the parent |
| a7 | seam test, no page can see it: the second `build_load_context` of one `try_load_iframe_entity`, after the VM's URL was changed | it holds the value read at the start | the snapshot is read again in the second call |
| a8 | `<iframe loading="lazy" src="f.html">` out of view; the parent's `pushState(null, '', '/new/p')`; the frame resumes | the request is `https://parent.example/new/f.html`. The test names F (§8) | the snapshot is stored with the pending entry |
| a9 | the parent has `<base href="https://cdn.example/a/">`: a frame with no `src`, its `baseURI` and `fetch('x')`; a frame with `src="f.html"`, its request | `https://cdn.example/a/`, `…/a/x`; `https://cdn.example/a/f.html` | the parent's URL is always handed down |
| a10 | the parent has `<base href="sub/">`: the same frames. The test names PR c2 | `baseURI` is the parent's URL; the request is `https://parent.example/dir/f.html` | `about:blank` is handed down |
| a11 | VM, a Document with `AboutBaseUrl` and the URL `about:blank`: `pushState` with `'about:blank#a'`, `''`, `'/x'`, `'#a'` | works; works; "SecurityError"; "SecurityError" | the rewrite check is given the base; the parse is given the URL |
| a12 | VM, the same Document with `<base href="https://other.example/">` and the origin of `https://parent.example`: `new Worker('w.js')`; `new Worker('https://parent.example/w.js')`. A Document loaded from `https://parent.example/p` with an opaque origin: `new Worker('w.js')`; `new Worker('data:text/javascript,0')` | refused, as not same origin; made. Refused; made | the check uses the base's origin; the opaque origin is replaced by the URL's |
| a13 | VM, the Document of a11 with the origin of its creator: `navigator.serviceWorker.register('sw.js')`; `getRegistration('x')`; the second with an opaque origin | rejects with "SecurityError" (Service Workers, *Register* 2: the client's creation URL is `about:blank`); resolves; rejects with "SecurityError" (§3.4.4 step 6) | the validation is given the base; `getRegistration` stays on `current_url`; step 6 takes the base's origin |
| a14 | VM, a Document with the URL `https://parent.example/dir/page`, no `AboutBaseUrl`, and `<base href="/b/">`: `fetch('x')`, `location.href = 'x'`. The test names PR c2 | on `https://parent.example/dir/` | the `about:` test is left out |
| a15 | `elidex-dom-api`: clone a Document with `AboutBaseUrl` | the clone's `document_base_url` is the same URL | the copy is missing; the clone answers `about:blank` |
| a16 | VM, the Document of a11: `new DOMParser().parseFromString('<a href=x>', 'text/html')`, the `href` of its `a` | `x` is not resolved: the new document's URL is `about:blank` and it has no about base URL (HTML §8.5.1 step 3) | the seed of the new document is moved to `api_base_url` |
| a17 | a `srcdoc` frame; a frame loaded from a URL; an error document | none of the three Documents has `AboutBaseUrl` | every arm writes the component |
| a18 | `elidex-dom-api`: `api_base_url` over a Document with `AboutBaseUrl` and `<base href="about:blank">`; over one without the component and with the same `base` | `about:blank`; the document's URL | the `about:` test is applied to a Document with the component |
| a19 | VM, a Document at `https://parent.example/dir/page` with `<base href="https://other.example/b/">`: `fetch('x')`, `new Request('x').url`; `getRegistration('x')`; `getRegistration('https://parent.example/dir/')`; `pushState(null, '', 'x')` | both on `https://other.example/b/`; rejects with "SecurityError"; resolves; "SecurityError" | `api_base_url` returns the document's URL; step 6 is left out, or takes the base's origin; the rewrite check is given the base |
| a20 | VM, a Document at `https://parent.example/dir/page`, no `AboutBaseUrl`, with an absolute `href` that is an `about:` URL, `<base href="about:blank">`: `fetch('x')`, `new Request('x').url`; then the `href` is set to `https://other.example/b/`: `fetch('x')`. The test names PR c2 | both on `https://parent.example/dir/`; on `https://other.example/b/` | the `about:` test is left out, or its result is kept after the `base` has changed |

- Shell cells (a1 to a10, a17) go into `content/iframe_about_base_url_tests.rs` (NEW). VM cells (a11 to a14, a16, a19, a20) go into `tests/tests_api_base_url.rs` (NEW), so `tests/tests_dom_parser.rs` (989 lines) and `tests/tests_base_href.rs` (627) are not extended. a15 and a18 go into the test module of `element/document_base.rs` (535).
- a12 says "refused": the constructor throws. The spec's result is in §8.

## §8. Known differences that stay

| Difference | Receiver |
|---|---|
| A lazy frame's `src` is parsed when the frame resumes. HTML parses it when the attributes are processed (§4.8.5, shared attribute processing steps 2.1, before step 2.6 of *process the iframe attributes*). The snapshot itself is read at the right time: *navigate* runs at the resume | PR F of `docs/plans/2026-12-window-load-waits.md` (cell a8) |
| The snapshot is read at the shell's scan, not in the insertion steps | `#11-frame-navigable-created-at-reconcile` |
| A document loaded from a URL whose `base` has a relative `href`, or an `about:` URL: its readers and its frames use the document's URL (A5) | PR c2 (cells a10, a14, a20) |
| Links, forms and the loader of a document loaded from a URL do not read its `base` element | PR d |
| A worker script that is not same origin: the constructor throws. HTML fires `error` at the Worker object (*run a worker* 13, a network error) | `#11-worker-script-refusal-is-an-exception` |
| An auxiliary browsing context's initial `about:blank` gets its opener's base (§7.3.2.1 step 5.2 with a creator and no embedder). `window.open` makes no such context | `#11-browsing-context-model-window-open-postmessage` |
| The source of a worker's secure-context flag is not touched | PR b |
| `WebSocket` takes absolute URLs only | PR w (Window), PR g (worker) |
| A `base` element in a cloned Document has no frozen URL until it is inserted again | PR c1 |
| URLs are parsed as UTF-8, not in the document's encoding | PR f |
| Frames in frames are not loaded; a18 tests the nested case at the function | `#11-nested-iframe-loading` |

## §9. The PR

| Commit | Content |
|---|---|
| 1 `feat(dom)` | `AboutBaseUrl`, `set_about_base_url`, `fallback_base_url` and its callers, the clone row; cell a15 |
| 2 `fix(workers)` | `resolve_worker_script_url` takes the origin, so that the check does not follow the base when commit 3 moves it |
| 3 `refactor(vm)` | `api_base_url`, `VmInner::api_base_url`, the seven sites; steps 5 and 6 of `getRegistration`; cells a11 to a13, a14, a16, a18, a19, a20 |
| 4 `fix(shell)` | `PipelineResult::api_base_url`, the snapshot, `IframeLoadContext`, `PreEvalFrameState`, the `Blank` arm; the other cells |

- `PreEvalFrameState` is built at 12 sites: two in `content/iframe/load.rs`, one in `pipeline/error_document.rs`, nine in tests (`git grep -nE 'PreEvalFrameState \{$' -- crates/shell` has 15 lines at `3a0da18bf`: these, the type and two signatures). There is no `Default`, so each must name the new field.
- Hot paths: none. Each new lookup is made when a URL is parsed or a document is built, not in layout, style, dispatch, GC or paint. Neither style nor layout reads `AboutBaseUrl`, so `screen.rs` `Inputs` does not change.

**Text and comments.**

- `element/document_base.rs`: the docs of `document_base_url`, `recompute_document_base`, `initialize_base_url_for_document` and `initialize_from_tree` say that the fallback is `about:blank`; they name `fallback_base_url`. The line that names `#11-csp-base-uri` names `#11-document-base-url` (PR e).
- `element/href_accessor.rs` and `crates/core/elidex-ecs/src/lib.rs` (`about_blank_url`): `#11-document-url-real-navigation` becomes `#11-document-base-url` (PR c2).
- `resolve_url` (`host/location.rs`), `parse_url` (`host/request_response/mod.rs`), and the comments at the joins in `host/event_source.rs`, `host/history.rs`, `host/worker.rs` and `host/service_worker/container.rs` say "the API base URL" and cite the step of §3.
- `resolve_worker_script_url`: "same-origin with `base`" becomes "same origin with `origin`".
- `parent_url` of `IframeLoadContext` (`content/iframe/types.rs`): its doc says what it still serves (the `srcdoc` document's URL and the referrer); the new field takes "for relative URL resolution".
- `dom/tree_clone.rs`: `AboutBaseUrl` gets a row "copy (cloning steps)", HTML §3.1.1.

**File lengths** (`wc -l` at the base): `crates/core/elidex-ecs/src/components.rs` 843, `content/iframe/load.rs` 790, `pipeline.rs` 764, `host/request_response/mod.rs` 653, `crates/dom/elidex-dom-api/src/element/document_base.rs` 535, `host/worker.rs` 513, `content/iframe/lifecycle.rs` 488, `host/location.rs` 452, `host/event_source.rs` 452, `crates/api/elidex-api-workers/src/validate.rs` 408, `host/navigation.rs` 391, `host/service_worker/container.rs` 382, `host/history.rs` 334. None reaches 1000. `crates/core/elidex-ecs/src/dom/mod.rs` has 958 and is not extended.

**Risks.**

- An existing test may assert another result for a relative URL in an `about:blank` frame. The implementer lists each such test and changes it only if a step of §3 says so.
- A bind that runs again calls `initialize_from_tree` again. The fallback does not change (I-3), so the frozen URLs do not move.
- `set_about_base_url` must run before the first freeze (I-3). It asserts in debug builds that no `base` element of the Document has a `BaseFrozenUrl` yet.
