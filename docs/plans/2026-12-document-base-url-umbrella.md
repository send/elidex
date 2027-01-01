# The base URL of a document and of a worker: one path (umbrella of `#11-document-base-url`)

- Owner: the DOM/form lane (L3) since 2026-12-25 (PM 3511); the Layout lane before. Re-evaluation of the slot: 2027-01-31.
- Base for code cites and counts: `3a0da18bf`. Everything here was read, not run. Shell paths without a prefix are under `crates/shell/elidex-shell/src/`; VM paths without a prefix are under `crates/script/elidex-js/src/vm/`.
- Plans: `docs/plans/2026-12-about-base-url.md` (PR a), `docs/plans/2026-12-frame-document-url.md` (PR b), `docs/plans/2026-12-parsed-base-freeze.md` (PR c1). PR b closes `#11-iframe-document-url-is-parents` (2027-01-15). Every later PR gets its own plan and `/elidex-plan-review`.

## §0. What the program is

The scope is `docs/plans/2026-09-inline-box-predicate.md` §0.6 item 18 (the user's decision of 2026-09-29, option B), taken over as it is. Item 19 and edge E31 of that memo (its gate, option (2′) of 2026-09-30) hold as written. This memo changes none of them; it says how the scope is cut into PRs.

- **The fact.** A relative URL is parsed against the *API base URL* of the settings object that parses it (HTML §8.1.3.2). For a Window that is the document base URL (§2.4.3); for a worker, the worker global scope's url (§10.2.6.2).
- **The end state.** One function answers "what is the base URL here", for every reader in the VM, the shell and the loader. Its inputs are facts of the Document entity (components) and of the worker's global; no reader joins a string to a URL field of its own choice.
- **Why it is in this order of work.** IBP-classify reads the base for an image's source (E31) and waits for the gate of §6. The frame's `about:` documents are the first documents for which all inputs of the function exist, so they come first.
- **Ways not taken.** (1) The frame's URL and base fixed in a slot of their own: that splits the base between slots, against item 18. (2) The document's URL moved into the ECS first: needs the user's ratification (§2, P-2) and nothing in PR a or PR b needs it. (3) Each reader fixed where it is: leaves N joins, against "One issue, one way".

## §1. The readers: a property, not a list

A reader is every production URL parse that reads one of these base URLs: directly (*encoding-parse a URL*, HTML §2.4.2), through a snapshot that the spec takes at one of its steps, or through the API base URL. The population is derived at the head of each PR's plan with these commands; §1.1 says for each line who moves it, or why it is no reader. A count is a measurement at a named head, not a target. `import()` is not compiled (`compiler/expr.rs` rejects `DynamicImport`); whoever adds it reads the script's base URL (HTML §8.1.4.1) through the same function.

| | Command | Finds | At `3a0da18bf` | Control (a known hit) |
|---|---|---|---|---|
| C1 | `git grep -nP '^(?!\s*//).*navigation\.current_url' -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/tests'` | the VM's one field that serves as base, URL, origin source and referrer source | 30 lines | `host/location.rs`, `resolve_url` |
| C2 | `git grep -nP '\.join\(' -- crates/shell/elidex-navigation/src crates/shell/elidex-shell/src/content/iframe crates/shell/elidex-shell/src/app/navigation.rs crates/script/elidex-js/src/vm/host crates/api/elidex-api-workers/src crates/dom/elidex-dom-api/src/element ':!*/tests/*' ':!*tests.rs'` | the joins themselves; a PR that finds a join outside these paths adds the path | 23 lines | `content/iframe/load.rs`, `from_attributes` |
| C3 | `git grep -nP '^(?!\s*//).*(resolve\|parse)_nav_url\(' -- crates/shell ':!*_tests.rs'` | the shell's navigations (links, forms, requests taken from the VM, history) | 13 lines | `content/form_input.rs` |
| C4 | `git grep -n 'response\.url' -- crates/shell/elidex-navigation/src/loader.rs` | the loader's resolutions (style sheets, scripts, images, manifest) | 14 lines | the same file, `load_images` |
| C5 | `git grep -nP '^(?!\s*//).*Url::parse\(' -- crates/script/elidex-js/src/vm/host ':!*/tests/*'` | parsers that take no base | 16 lines | `host/websocket.rs` (the `WebSocket` constructor) |

(`\|` in the tables of this section is a Markdown escape for `|`.)

### §1.1 Who moves each line

Each function was read, not only its line. "Moves" means that the parse takes the answer of the one function of §4. A line that serves a Window and a worker alike has two entries.

| | Lines | What they are | Moved by, or why no reader |
|---|---|---|---|
| C1 | 7 | `resolve_url` (`host/location.rs`), push and replace (`host/history.rs`), the `EventSource` constructor, `parse_url` (`host/request_response/mod.rs`), the `Worker` constructor, `register` and `getRegistration` (`host/service_worker/container.rs`) | **a** in a Window; **g** where a worker reaches the same code |
| C1 | 15 | getters and component setters of `Location`, `reload`; `document.URL`; the three reads of `document.cookie`; the rewrite check, the kept URL and the write of push and replace; the URL of a storage event; the scope match of a controller; the URL of a `DOMParser` document; `current_url()` of the engine | no reader: the document's URL itself |
| C1 | 1 | `document_origin` (`host/navigation.rs`) | no reader: the origin source (h, item 19) |
| C1 | 3 | the default referrer, twice (`host/fetch/dispatch.rs`); the secure-context flag (`host/worker.rs`) | no reader; b gives both their own source |
| C1 | 1 | the seed in `sw_thread.rs` | the write from which a service worker reads its base today: **g** ends those reads; the field stays as origin source until h |
| C1 | 3 | test modules (`tests_engine_s1b.rs`, `host/fetch_tick.rs`) | no reader |
| C2 | 7 | the joins of C1's first row, `register`'s two, without the `Worker` constructor's | **a**, **g** as there |
| C2 | 1 | `resolve_worker_script_url` (`validate.rs`) | **a**: its caller, the `Worker` constructor, gives the base |
| C2 | 1 | `from_attributes` (`content/iframe/load.rs`) | **a** |
| C2 | 1 | `importScripts` (`host/worker_scope.rs`) | **g** |
| C2 | 1 | the freeze (`element/document_base.rs`) | inside the function: it parses with the fallback base URL. a (about base URL), c1 (its time, and the document's URL for the first `base` of the parse), c2 (the document's URL for the others) |
| C2 | 1 | `parse_with_base` (`element/href_accessor.rs`): `href` of `a`, `area` and `base`, and their URL components | reads `document_base_url`, the inner part of the function, and for `base` the fallback; no second path. a and **c2** complete the value |
| C2 | 3 | `loader.rs`: the manifest link, `resolve_and_fetch`, the URL in a log | **d**. `resolve_and_fetch` also serves `fetch_background_images`, which only a test calls; whoever calls it gives the style sheet's base URL (css-values-4 §4.5.1) |
| C2 | 1 | `parse_nav_url` (`app/navigation.rs`) | **d** |
| C2 | 2 | `host/url/mod.rs` | no reader: the base is an argument of the page (URL §6.1) |
| C2 | 5 | two comments, two joins of strings, one join of a thread | no reader |
| C3 | 3 | a link (`content/link_nav.rs`, `app/events.rs`), a form's action (`content/form_input.rs`) | **d** |
| C3 | 7 | requests taken from the VM: `location` and `window.open` (`content/drain_host.rs`, `app/drain_host/host.rs`, three in `content/navigation.rs`), push and replace (`content/navigation.rs`, `resolve_state_url`) | no reader: the VM has parsed the string at the step of the call, so it is absolute (or the constant `about:blank`). **d** takes the base away from these calls, so that they cannot become a second path |
| C3 | 3 | the two definitions, and the call of one in the other | — |
| C4 | 4 | style sheets, scripts, images, the manifest link | **d** |
| C4 | 3 | the same URLs in a log | **d**, with the base of the fetch that they report |
| C4 | 7 | the response's URL as the document's URL, as the result of a fetch, or in a log | no reader |
| C5 | 1 | the `WebSocket` constructor | **w** in a Window, **g** in a worker |
| C5 | 1 | the first half of `parse_url` | **a**: one parse with the base takes the place of both halves |
| C5 | 4 | `host/url/mod.rs` | no reader, as in C2 |
| C5 | 1 | `href` setter of `URL` (`host/url/setters.rs`) | no reader: *basic URL parser* without a base (URL §6.1) |
| C5 | 1 | `request_base_from_vm` (`host/fetch/dispatch.rs`) | no reader: the stored URL of a `Request`, absolute since its constructor |
| C5 | 3 | the scopes in `getRegistration`, `fire_message` and `sw_controller_scope_url` | no reader: stored scopes, serialized from a parsed URL |
| C5 | 1 | `parse_about_blank` | no reader: a constant |
| C5 | 4 | test modules | no reader |

Outside these paths, the URL parses of page input at the same head are no readers: the validity of `<input type=url>` and `postMessage`'s target origin (both without a base), a redirect's `Location` (the response's URL), the members of a web app manifest (the manifest's URL), and the address bar.

**The end of (ii).** The plan of the last PR inside the gate shows, at its head:

| Command | At `3a0da18bf` | After |
|---|---|---|
| Z1: C1's command with `(navigation\.current_url\.join\(\|base = .*navigation\.current_url)` | 7 | 0 |
| Z3: C3's command with `(_nav_url\(.*pipeline\.url\|base = .*pipeline\.url)` | 7 | 0 |
| Z4: C4's file with `(resolve_and_fetch_text\|display_reference\|load_images\|extract_manifest_url)\(.*response\.url` | 7 | 0 |
| C1 to C5 again | the table above | every line is in a "no reader" row, is inside the function, or parses with the function's answer |

## §2. Invariants of the program

- **P-1 one path**: a URL parse that needs a base calls the one function of §4. No reader keeps a second way to the same base.
- **P-2 one home for each fact**: the document's URL stays where it is, `navigation.current_url` of the VM; the shell's `pipeline.url` is a copy (§2.1). **Moving it needs the user's ratification** (item 18); only PR c2 can move it, after that (§8.1). The about base URL is a component on the Document. The worker's url is `GlobalScopeKind`'s `script_url`; **no new representation of it is made before the gate**.
- **P-3 base, URL and origin are three facts**: a check on the document's URL or origin never takes the base, and the base never takes an origin with it.
- **P-4 each reader's time**: a reader reads the base at the step where its processing model reads it. A snapshot is a value, not a link to its source.
- **P-5 no reader gets worse**: a branch of the function is switched on only when its inputs are complete; until then the reader answers as on main.

| Pair | Where they meet | What holds |
|---|---|---|
| P-1 × P-2 | the function needs the document's URL | it is an argument, given from the URL's home by the caller; the function makes no second home |
| P-1 × P-5 | a document loaded from a URL, before PR c2 | the function answers with the frozen URL of its first `base` element where that is right already, else with the document's URL as on main (§4, second branch) |
| P-2 × P-3 | `current_url` is read as base, URL, origin source and referrer source | PR a takes the base out, PR b the referrer source and the secure flag; the origin source is PR h's and `#11-dedicated-worker-settings-origin-seed`'s (item 19) |
| P-3 × P-4 | a frame's snapshot of its creator's base | it carries a URL only; the frame's origin is installed apart from it |
| P-4 × P-5 | a lazy frame's `src`, a frame made at the scan | their times stay as on main; the receivers are named in PR a's plan |
| P-2 × P-4 | a worker whose script was redirected | the url keeps its one representation; `#11-worker-url-ignores-script-redirect` writes the response's URL into it |

### §2.1 The document's URL: the home, the copy, the writers

- **The home is the VM's `NavigationState::current_url`.** `PipelineResult::url` is the shell's copy.
- **Writers.** Two events write both in one function: the build of a document (`prepare_script_runtime`, with the URL that the pipeline gets), and a step inside the same document (`same_document_step`, in `content/navigation.rs` and in `app/navigation.rs`). `pushState` and `replaceState` write the VM's at the call; the shell writes the copy when it drains the request (`apply_push_replace_state`, `apply_state_change`), and sets the VM's to the same value again.
- So the two differ only between a script's `pushState` and that drain, and then the VM's is the document's URL (HTML §7.4.4).
- **Rule.** Every caller of the function, in the VM and in the shell, gives the VM's value; the shell reads it through `runtime.current_url()`. None gives `pipeline.url`. PR a does so for frames; PR d moves the last parses that take the copy as a base (Z3). What reads the copy after that is no base: the test for a same-document navigation, the URL of a history step that names none, the window's address and title.
- **An error document** has no `pipeline.url`; the URL that the user sees is its history entry's. The function gets the VM's value here too: `about:blank`, which nothing overwrites. HTML §7.5.7 gives such a document a new response, so no URL, and a null about base URL; `about:blank` is elidex's value for that. No relative URL parses against it, as with no base. The entry's URL never goes to the function. PR d's plan has the cell.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (PR) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §8.1.3.2 Environment settings objects | API base URL | Window; worker | a (Window, `about:` documents), c2, g | ✗ (worklets: none exist) | yes |
| WHATWG HTML §7.2.2.6 Script settings for Window objects | the API base URL | the Document's base URL | a, c2 | ✓ | yes |
| WHATWG HTML §2.4.3 Document base URLs | document base URL 1, 3; fallback base URL 1, 2 | `base` element; about base URL; document's URL | a (fallback 1), c2 (fallback 2) | ✗ (document base URL 2: nothing in elidex sets an override) | yes |
| WHATWG HTML §2.4.2 Parsing URLs | encoding-parse a URL 1–5 | the encoding; the base | f (1–3), a to g (4) | ✓ | yes |
| WHATWG HTML §3.1.1 The Document object | about base URL; cloning steps | null; set; copied | a, b | ✓ | no |
| WHATWG HTML §4.2.3 The base element | set the frozen base URL 1–3 | when; parse; allowed | c1 (when; parse with fallback 2 for the first `base` of the parse), c2 (the same for the others), e-min and e (allowed) | ✓ | yes |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 6.4, 25.5 | `about:blank`; `about:srcdoc` | a, b | ✓ | no |
| WHATWG HTML §10.2.6.2 Script settings for workers | the API base URL; 3 | the url; the origin | g; h and item 19 | ✓ | yes |
| WHATWG HTML §10.2.4 Processing model | run a worker 13, the response's URL | the write point of the url | `#11-worker-url-ignores-script-redirect` | ✓ | no |
| CSP3 §6.3.1.1 Is base allowed for document? | all | allowed; blocked; the report | e-min, e | ✓ | yes |
| WebSockets §3.1 Interface definition | constructor 1, 2 | relative; absolute | w (Window), g (worker) | ✓ | yes |

**Breadth**: K=3, M=11. A program of ten PRs (§5).

### §3.1 User-input touch audit

The strings come from the page in every row marked "yes". They reach the same URL parser as on main; what changes is the base. A check that follows a parse (same origin, scheme, can the URL be rewritten) takes the document's origin or URL (P-3), so a base that the page sets with a `base` element moves no check.

## §4. The one function and its branches

`api_base_url(dom, document, document_url)` (NEW, PR a) in `crates/dom/elidex-dom-api/src/element/document_base.rs`. The VM and the shell each have one method that calls it with their Document and the URL from its home.

| Branch | Spec | On the head of PR a | Changed by |
|---|---|---|---|
| Window; the Document has an about base URL | §2.4.3, all steps that elidex has | complete: the first `base` element's frozen URL, else the about base URL | a (`about:blank` frames), b (`srcdoc` frames) |
| Window; the Document was loaded from a URL | §2.4.3 document base URL 1; fallback 2 | the first `base` element's frozen URL if that is not an `about:` URL, else the document's URL. An absolute `href` whose scheme is not `about`, `data` or `javascript` is right; any other `href` is right from PR c1 for as long as its element, which was the first one when the parse ended, stays the first and keeps its `href`; every other is frozen against `about:blank` until PR c2, so the document's URL answers for it | c1 (the first of the parse), c2: the `about:` test goes |
| what a Document hands to a frame it makes | *navigate* 6.4 | the same function on the creator's Document | — |
| the frozen base URL: its time and *Is base allowed for Document?* | §4.2.3 | the first `base` of the parse: right after the parse; every other: at the bind | c1 (time), e-min and e (check) |
| a dedicated worker; a service worker | §10.2.6.2; Service Workers, *Setup ServiceWorkerGlobalScope* | not through the function: `current_url`; `script_url` for `importScripts`; no base for `WebSocket` | g |
| the encoding of the parse | §2.4.2 | UTF-8. PR f has landed: the Document's `DocumentEncoding`, or UTF-8 without one, in one value with the base (`UrlEnvironment`) | f |

## §5. The PRs

| PR | Scope | Waits for | Its plan decides |
|---|---|---|---|
| **a** | `AboutBaseUrl`; `api_base_url`; the VM's Window readers and the frame's `src` and snapshot call it; `about:blank` frames are right; `srcdoc` frames are not touched | nothing | written |
| **b** | `about:srcdoc` in the URL's present home; the `srcdoc` document's about base URL; the referrer source; one reader of the secure-context flag | a | written |
| **w** | `WebSocket`'s relative URL in a **Window**: constructor steps 1 and 2 on the function. In a worker the constructor takes absolute URLs only, until g | a | the error for a failed parse |
| **c1** | the first `base` with `href` that the parser made is frozen right after the parse against the document's fallback base URL, which the loader has; the bind keeps it. No new reader. For every other `base` the fallback stays as PR a leaves it, and so does the `about:` test | a | the step at which it is frozen |
| **c2** | fallback step 2 for every other `base`, for `baseURI` and for the `href` of a `base`: the document's URL as the fallback of a document loaded from a URL; a `base` that becomes the first one is frozen again at that moment, against the fallback of that moment; the `base` of a cloned Document; the `about:` test in the function goes; the URL of a Document that is not bound (cells `DBU-I-URL`, `DBU-I-documentURI`) | a, b, c1; **the user's answer on the home of the document's URL (§8.1)** | what a same-document URL change does to the cached base; which `[ReflectURL]` getters turn with it |
| **e-min** | *Is base allowed for Document?* at the freeze, for the `base-uri` directive alone: the document's CSP list in F19's home (`DocumentCspList`), written from the response's headers, from the `<meta http-equiv>` elements of the parse, and as a copy for a local document: `about:srcdoc` from its parent, another one from its initiator, each at its own time. Plan: `docs/plans/2026-12-base-uri-at-the-freeze.md` | c1 | what stays for e |
| **d** | the shell's and the loader's readers on the function, each at its step's time; the requests taken from the VM are parsed without a base. An element of the parse takes the document's URL if the parser created it before the first `base` with `href`, else the base. Images that are fetched together, and a failure that they share, are known by the resolved URL, not by the base. Plan: `docs/plans/2026-12-base-element-readers.md` | c1, e-min | which reader takes a snapshot and which reads live; the differences that stay until scripts run during the parse (`#11-parser-blocking-script-execution`) |
| **e** | the rest of *Is base allowed for Document?*: the document's CSP list with its other writers, and the report | e-min | the list of a document that takes its global object's |
| **f** | the document's encoding in *encoding-parse a URL*. Plan: `docs/plans/2026-12-document-encoding-in-url-parses.md` | c1, d | landed: the encoding is `DocumentEncoding` on the Document, and §1 of the plan lists which readers *encoding-parse* and which *parse* |
| **g** | the worker's and the service worker's readers on the function, `importScripts` and `WebSocket` included | a, w | how the function is reached where no Document exists, with `script_url` as the only representation |
| **h** | outside the gate: item 18's (b) the service worker's `WorkerLocation` and (c) its origin source; the comments that still name the two closed slots | g | how the origin source is read once it is apart from the URL |

Order: a → b → c1 → e-min → d → f; e after e-min; w any time after a, then g, then h; c2 after b, c1 and the user's answer. No other PR waits for c2: until it lands, the readers that d moves answer by §4's second branch, which is right where the first `base` has a frozen URL of its own `href` that is no `about:` URL (an absolute one that is allowed; any of the parse while it stays the first and keeps its `href`), and else the same as before. Item 18's (a), the url written at *run a worker*'s response URL, is `#11-worker-url-ignores-script-redirect` (PM 3515): it puts another value into the one representation and waits for no PR here. Each PR re-points the comments that name `#11-csp-base-uri` or `#11-document-url-real-navigation`, the two slots closed into this program, in the files it touches (`git grep -n -e 'csp-base-uri' -e 'document-url-real-navigation' -- crates`: 6 lines at `3a0da18bf`).

## §6. E31's gate

IBP-classify waits for the last of w, c1, c2, e-min, d, e, f and g.

| Gate (item 18) | Met by |
|---|---|
| (i) the canonical path has landed | a brings the function with one complete branch; c2 completes the Window, g the workers |
| (ii) every reader the property defines has moved, Window, worker and service worker alike | §1.1, line by line: a (seven VM sites, the frame's `src`), w (`WebSocket` in a Window), d (shell and loader), g (workers, `WebSocket` there included), c2 (the value of the `href` getters). Shown at the end by Z1, Z3, Z4 and C1 to C5 |
| (iii) the document URL and the about base URL | a (about base URL), b (`about:srcdoc`), c2 (the document's URL as fallback) |
| (iii) the frozen base URL with its §4.2.3 write time | c1 (the first `base` of the parse), c2 (the others) |
| (iii) *Is base allowed for Document?* with the `<meta>` writer | e-min (`base-uri` at the freeze), e |
| (iii) the document encoding | f: landed |
| In scope, outside the gate | item 18's (a): `#11-worker-url-ignores-script-redirect`; (b) and (c): h; the comment re-points; of PR b, the referrer source and the secure-context flag (other reads of `current_url`, item 19) |

## §7. Other programs

- `docs/plans/2026-12-window-load-waits.md`, PR F: its `Queued(params)` carries the values that PR a and PR b read when a frame's navigation starts. PR a's plan names them.
- `docs/plans/2026-12-unload-at-commit.md`, PR 2: edits the same function as PR a (`try_load_iframe_entity`). Whichever lands later keeps both orders.
- `#11-referrer-policy`, `#11-secure-context-window-interface-gating`, `#11-browsing-context-model-window-open-postmessage`, `#11-nested-iframe-loading`, `#11-frame-navigable-created-at-reconcile`: receivers named in the two plans.
- B1 (`docs/plans/2026-06-agent-scoped-ecsdom-world.md`): not a precondition, except of PR c2 under answer 2 of §8.1. The components of this program are facts of one Document, `Send + Sync`, with no VM handle.

## §8. Decided, and what needs the user

Decided (PM 3511): the owner; PR a and PR b as the first two PRs; the about base URL as a component; the home of the document's URL does not move; one function, widened by later PRs; the two dates. Needs the user: §8.1.

### §8.1 The home of the document's URL

Item 18 leaves the answer to the user's ratification, whichever it is. The question is asked now, so that only PR c2 waits for it.

- **Why c2 needs it.** The freeze of a `base` element, `baseURI` and the `href` getters run on the DOM alone, and a Document that is not bound has no VM field for its URL. They need the URL as a fact that can be read from the Document.
- **Answer 1: a component on the Document, now.** `current_url` and `pipeline.url` go; their writers of §2.1 write the component. It supersedes the ruling of 2026-06-11 (`current_url` per VM until B1) for this one fact.
- **Answer 2: in the VM until B1.** c2 waits for B1, and with it E31's gate and everything behind IBP-classify.
- Not an answer: a copy on the Document beside the VM's field. That is two homes (P-2).

| PR | Answer 1 | Answer 2 |
|---|---|---|
| w, c1, e-min, e, f | nothing changes | nothing changes |
| d | no reader changes. If d lands first, c2 changes what is inside `PipelineResult::api_base_url`, and the loader's call drops its URL argument | nothing changes |
| g, h | nothing changes: a worker has no Document, and its url has its own representation (P-2) | nothing changes |
| c2 | follows c1 | waits for B1; until then a relative `base` and the URL of a Document that is not bound stay as §4's second branch and PR a leave them |
