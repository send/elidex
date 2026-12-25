# The URL of a `srcdoc` document, its referrer source, and the secure-context flag (PR b)

- Lane: DOM/form (L3). PR b of `docs/plans/2026-12-document-base-url-umbrella.md` (program `#11-document-base-url`). One PR (§8), after PR a (`docs/plans/2026-12-about-base-url.md`).
- Base for code cites: `72668770f`. Everything here was read, not run. Shell paths without a prefix are under `crates/shell/elidex-shell/src/`; VM paths without a prefix are under `crates/script/elidex-js/src/vm/`.
- Closes `#11-iframe-document-url-is-parents`.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| B1 | The URL of a `srcdoc` document is `about:srcdoc`. It goes into the URL's present home (`navigation.current_url` of the VM through `set_current_url`, and the shell's `pipeline.url`). | HTML §4.8.5 *process the iframe attributes* 1.3; §7.4.5 *create navigation params from a srcdoc resource* 2. The home: umbrella §2, P-2. |
| B2 | The `srcdoc` document gets its `AboutBaseUrl` from PR a's writer, in the same commit as its URL. | *navigate* 25.5.2; srcdoc resource 7. `about:srcdoc` is no base for a relative URL, so the two cannot land apart. |
| B3 | The referrer source of a `srcdoc` document is the URL of its nearest container document that is not `srcdoc`. It is a component, `SrcdocReferrerSource` (NEW). | Referrer Policy §8.3 step 3, "client", 2.3 and 2.4. |
| B4 | A request made in a Window whose Document has an opaque origin has no referrer. | The same, 2.2, for a Window only (the algorithm's step 2). `#11-referrer-policy` keeps step 8. |
| B5 | The top-level creation URL is a component on the Document of every frame, `TopLevelCreationUrl` (NEW). | HTML §7.3.2.1 step 11.1; §7.5.1 *create and initialize a Document object* 11.7 and 11.9.2. |
| B6 | One function answers "is this a secure context": `is_secure_context` (NEW). The `Worker` constructor and `serviceWorker.register` call it. | HTML §8.1.3.5 steps 2 and 3; Secure Contexts §3.2. CLAUDE.md, "One issue, one way". |
| B7 | A check on the document's URL keeps the URL and does not take the base. | HTML §3.1.4 (cookie-averse); §7.2.5 shared push/replace 5.3; Service Workers, *Register* 2; §12.2.1 *broadcast* 2; §8.5.1 step 3. |
| B8 | The origin does not change. | srcdoc resource 3 determines it from the sandboxing flags and the entry's origin, not from the URL; `prepare_script_runtime` installs it. |

**Why B5 is on the Document.** The top-level creation URL is a field of the settings object. In elidex a Window and its Document are made together in one World and end together, and every reader holds the Document. So the Document carries it, like the other two facts; a top document has none and its own URL is used (step 11.7). The answer of B6 reads only the scheme and the host of that URL, which *can have its URL rewritten* (§7.2.5, step 2) does not let a script change.

## §1. What reads the URL of a `srcdoc` document

After this PR, in a `srcdoc` document:

| Reader | Spec | Answer |
|---|---|---|
| `document.URL`, `documentURI` | DOM §4.5 Interface Document | `about:srcdoc` |
| `location` getters | HTML §7.2.4 | `href` `about:srcdoc`, `protocol` `about:`, `origin` `null`, `pathname` `srcdoc`, the rest empty |
| `location` component setters | §7.2.4, on a copy of the document's URL | they work on a copy of `about:srcdoc`; the shell takes no navigation request from a frame (§5) |
| `document.baseURI`, the `href` of `a`, `area`, `base`; every relative URL of an API | §2.4.3; §7.2.2.6 | the about base URL, or the frame's own `base` element (PR a's function), for every sandboxing flag set: *navigate* 6.4 reads the source document's document base URL as it is |
| `document_origin()`, and with it storage keys, `postMessage`, and the origin sent by `fetch`, `WebSocket` and `EventSource` | §7.3.2.1 *determine the origin* | not changed: the installed origin wins over the URL |
| the `Referer` header of a request | Referrer Policy §8.3 | §4.2 |
| `document.referrer` | HTML §7.5.1 step 20 | computed by `compute_referrer` as before; only its source argument is renamed (§4.2). The step itself is `#11-referrer-policy`'s |
| `document.cookie` | §3.1.4: the Document is cookie-averse, its URL's scheme is not an HTTP(S) scheme | the getter gives the empty string and the setter does nothing, for every origin (cells b11, b12) |
| the `url` of a `storage` event | §12.2.1 *broadcast* 2 | `about:srcdoc` |
| the secure-context flag of a worker | §8.1.3.5 | §4.3 |
| `history.pushState`, `replaceState` | §7.2.5 | only the fragment can change: `'about:srcdoc#a'` works; `'/x'` and `'#a'` resolve on the base and throw "SecurityError" |
| a fragment navigation | §7.4.2.2 *navigate* 16 | `#x` resolves on the base, so it does not equal the document's URL and is not a fragment navigation (§5) |
| `navigator.serviceWorker.register` | Service Workers §3.4.3 step 7; *Register* 2 | rejects with "SecurityError": the client's creation URL is `about:srcdoc`, whose origin is not the script's |
| the frame's active service worker | Service Workers §2.5.1 | does not read the URL: the section compares the origins of the document and of its creator. Not touched |
| a `DOMParser` document made there | HTML §8.5.1 step 3 | its URL is `about:srcdoc` and it has no about base URL, so its relative URLs do not resolve |
| messages of frame threads | none | they carry no URL; an `about:` document is always built in the content thread |

Not implemented, so no reader: `document.domain` (§7.1.1.2; `/usr/bin/grep -rn '"domain"' crates/script/elidex-js/src/vm/host crates/dom/elidex-dom-api/src` finds nothing, and the same command with `"referrer"` hits); `:target` (`parse_pseudo_class` in `crates/css/elidex-css/src/selector/parse.rs` has no arm); a reload of a frame alone (§7.4.3).

## §2. Invariants

- I-1: from its first script on, the URL of a `srcdoc` document is `about:srcdoc`, and it has `AboutBaseUrl` (PR a's I-1 then holds for it).
- I-2: `SrcdocReferrerSource` is on a Document exactly if it is an iframe `srcdoc` document. The frame's build writes it once, before the first script. Its value is never `about:srcdoc`. No clone copies it.
- I-3: `TopLevelCreationUrl` is on the Document of every frame, its error document included, and on no top document. It is written once, before the first script. A navigation of the frame carries it to the new Document. No clone copies it.
- I-4: the secure-context flag is read from `TopLevelCreationUrl`, or from the document's URL where there is none; never from a frame's own URL.
- I-5: a frame's origin does not depend on its URL (B8).
- I-6: a check on the document's URL takes the URL, not the base and not the referrer source (B7).
- I-7: of these decisions only B4 and B6 concern a Document that is not a frame's.

| Pair | Where they cross | Answer |
|---|---|---|
| I-1 × I-5 | the URL becomes `about:srcdoc`, whose origin is opaque | the installed origin is the parent's, or opaque by the flags (cells b5, b6) |
| I-1 × I-6 | `document.cookie`, `pushState`, `register`, the storage event | each reads `about:srcdoc` (cells b10, b11, b19, b20) |
| I-1 × I-2 | a request from the `srcdoc` document | the header comes from the component, not from the URL (cell b13) |
| I-2 × B4 | a sandboxed `srcdoc` document | no referrer; the origin is tested first, as in the algorithm (cell b14) |
| I-2 × nested `srcdoc` | the parent is a `srcdoc` document | the child takes the parent's component value, so the walk is one lookup (cell b21) |
| I-2 × `about:blank` | an `about:blank` frame | no component: step 2.3 walks out of `srcdoc` only (cell b14) |
| I-3 × error document | a frame's load fails, then a later load succeeds | the error document holds the value for the next Document (cells b17, b18) |
| I-3 × frame thread | a frame in a thread is navigated | the thread reads the value from its old Document (cell b17) |
| I-4 × I-1 | a worker made in a `srcdoc` frame | the top document's answer, not `about:srcdoc`'s (cell b15) |
| I-4 × a frame loaded from a URL | its own URL and the top's differ in scheme | the top's (cell b16) |
| I-4 × I-6 | `register` reads the flag and the URL | two arguments (cells b19, b25) |
| I-7 × B4 | a document loaded from a URL whose origin is opaque (a sandboxed frame) | the rule applies to it (cell b14) |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.8.5 The iframe element | process the iframe attributes 1.3 | `srcdoc` | `load_iframe`, the `Srcdoc` arm | ✓ | yes |
| WHATWG HTML §7.4.5 Populating a session history entry | srcdoc resource 2, 3, 7 | URL; origin; about base URL | the same arm | ✓ | no |
| WHATWG HTML §7.4.2.2 Beginning navigation | navigate 25.5 | `about:srcdoc` | `try_load_iframe_entity` | ✓ | no |
| WHATWG HTML §7.3.2.1 Creating browsing contexts | 11.1 | embedder | `build_load_context` | ✗ (11.2: no auxiliary context exists) | no |
| WHATWG HTML §7.5.1 Shared document creation infrastructure | create and initialize 11.7, 11.9.2 | top level; a container | `prepare_script_runtime`; the thread's `handle_navigate` | ✓ | no |
| WHATWG HTML §7.5.7 Loading a document for inline content that doesn't have a DOM | 5 | an error document goes through §7.5.1 | `error_document`, `NavigableFacts` | ✓ | no |
| WHATWG HTML §8.1.3.5 Secure contexts | 1.2.1, 2, 3 | a worker; `data:`; trustworthy | `is_secure_context` (NEW) | ✗ (1.3: no worklet exists) | no |
| Secure Contexts §3.2 Is url potentially trustworthy? | 1, 2, 3 | `about:`; `data:`; the origin | `url_is_potentially_trustworthy` (NEW) | ✓ | no |
| Referrer Policy §8.3 Determine request’s Referrer | 3, "client", 2.2 to 2.4, 3 | opaque; walk; URL; not a Window | `VmInner::referrer_source` (NEW); `build_load_context` | ✗ (8, the policies: `#11-referrer-policy`) | no |
| WHATWG DOM §4.5 Interface Document | `URL`, `documentURI` getters | the document's URL | `document_url_value` (`host/document_accessors.rs`, no edit) | ✓ | no |
| WHATWG HTML §7.2.4 The Location interface | the getters | a URL with an opaque path | `host/location.rs` (no edit) | ✓ | no |
| WHATWG HTML §3.1.4 Resource metadata management | cookie-averse | the URL's scheme | `host/document_accessors.rs` (no edit) | ✓ | yes |
| WHATWG HTML §7.2.5 The History interface | shared push/replace 5.3 | may be rewritten | `host/history.rs` (no edit) | ✓ | yes |
| WHATWG HTML §12.2.1 The Storage interface | broadcast 2 | the document's URL | `host/storage.rs` (no edit) | ✓ | no |
| Service Workers §3.4.3 register(scriptURL, options) | 7 | the client's creation URL | `validate_registration` | ✗ (the interface is not hidden outside a secure context: §7) | yes |
| WHATWG HTML §8.5.1 The DOMParser interface | parseFromString 3 | the new document's URL | `host/dom_parser.rs` (no edit) | ✓ | yes |

**Breadth**: K=5, M=16. One PR, although K is past the line where a split is recommended: the rows outside HTML are what keeps a reader's answer when the URL changes (the referrer source, the flag's source, the validation of `register`, the getters). Commits 1 to 3 of §8 land them before the URL changes, so that no reader's answer moves with it.

### §3.1 User-input touch audit

- `srcdoc` comes from the page and is parsed as on main. `about:srcdoc` is a constant: no part of the page's text reaches the document's URL.
- The three values that reach the frame (the base, the referrer source, the top-level creation URL) are values of its ancestors, not input of the frame. The frame's sandboxing flags do not change them; B4 is the one rule that reads the origin.
- `register` and the `Worker` constructor get the flag from `is_secure_context`, whatever URL the page passes.

## §4. Where things live

### §4.1 Layering

| Fact or reader | Site | Engine-independent function | Crate |
|---|---|---|---|
| `about:srcdoc` | the `Srcdoc` arm of `load_iframe` | `about_srcdoc_url` (NEW), beside `about_blank_url` | `elidex-ecs`, `lib.rs` |
| `SrcdocReferrerSource(Url)` (NEW), `TopLevelCreationUrl(Url)` (NEW) | — | the components, beside `AboutBaseUrl` | `elidex-ecs`, `components.rs` |
| their writers | `prepare_script_runtime` (`pipeline.rs`), where it installs the frame's origin | `set_srcdoc_referrer_source` (NEW), `set_top_level_creation_url` (NEW) | `elidex-dom-api`, `document_environment.rs` (NEW) |
| the referrer source | `VmInner::referrer_source` (NEW, `host/navigation.rs`), called by the two callers of `attach_default_referer` (`host/fetch/dispatch.rs`); `build_load_context` for a frame's request | `referrer_source_url(dom, doc, document_url)` (NEW): the component's value, or `document_url` | `elidex-dom-api`, the same file |
| the top-level creation URL of a Document | `build_load_context`; the thread's `handle_navigate` | `top_level_creation_url(dom, doc, document_url)` (NEW): the component's value, or `document_url` | the same file |
| the secure-context flag | `host/worker.rs`; `host/service_worker/container.rs` | `is_secure_context(dom, doc, document_url)` (NEW): §8.1.3.5 steps 2 and 3 over `top_level_creation_url` | the same file |
| *Is url potentially trustworthy?* | — | `url_is_potentially_trustworthy` (NEW): steps 1 and 2, then `SecurityOrigin::is_potentially_trustworthy` (`elidex-plugin`), and `file:` by Secure Contexts §3.1 step 6 | the same file |
| the copies | — | none: `dom/tree_clone.rs` gets a row "deliberate non-copy" for both components (a clone has no browsing context) | `elidex-ecs` |

The values travel in `PreEvalFrameState`, which gains `srcdoc_referrer_source: Option<url::Url>` and `top_level_creation_url: Option<url::Url>`. `PreEvalFrameInputs` and `NavigableFacts` gain `top_level_creation_url`. `NavigableFacts::top_level()` has `None`.

### §4.2 The referrer source

- `SrcdocReferrerSource` holds the parent's own referrer source: the parent's URL, or for a `srcdoc` parent the value of its component. `build_load_context` reads it with `referrer_source_url` into `parent_referrer_source` of `IframeLoadContext`, the renamed `parent_url` (PR a took its other use away).
- Only the `Srcdoc` arm passes `Some`. An `about:blank` document gets none: its referrer source is its URL, and an `about:` URL gives no referrer (Referrer Policy §8.4).
- `VmInner::referrer_source` returns `None` in a Window whose origin is opaque (B4), else `referrer_source_url`. In a worker it returns `current_url` as today (step 3, "client", 3: the creation URL).
- `compute_referrer` (`content/iframe/referrer.rs`) and `same_origin_referrer` (`content/iframe/load.rs`) get the same source for a frame's request and for `document.referrer`.
- The value is a snapshot taken when the frame's navigation starts. The spec reads the container's URL at the request.
- `compute_default_referer` (VM, one policy) and `compute_referrer` (shell, eight policies) stay two implementations of step 8. `#11-referrer-policy` gets a line.

### §4.3 The secure-context flag

- Three predicates exist: `is_secure_context` of `elidex-api-sw` (`security.rs`), `url_is_secure_context` (`host/worker_scope.rs`), and `SecurityOrigin::is_potentially_trustworthy`. The new reader calls the third. The first two are deleted with their tests: each has one caller, and both callers move.
- `validate_registration` takes the flag as an argument (`secure_context: bool`) in place of computing it from the page's URL; its same-origin test keeps the document's URL.
- The parent passes `top_level_creation_url` of its own Document: its component's value, or its URL if it is the top document. Every frame gets it, not only the `about:` ones: the rule is one rule.
- The thread's `handle_navigate` (`content/iframe/thread.rs`) reads it from the old pipeline's Document, as it reads the sandboxing flags from the old runtime, and puts it into `PreEvalFrameInputs` and into the `NavigableFacts` of an error document.
- A top document with no URL has `about:blank`, which step 1 of §3.2 calls potentially trustworthy.

## §5. Order, and what is handed over

- **PR a** lands first: `AboutBaseUrl`, `api_base_url`, the snapshot in `try_load_iframe_entity`.
- **`docs/plans/2026-12-window-load-waits.md`, PR F.** `Queued(params)` carries the three values read when a navigation starts: the base, the referrer source, the top-level creation URL. A lazy `srcdoc` frame takes them when it resumes; that is the spec's time (*process the iframe attributes* 1.3 runs then).
- **`docs/plans/2026-12-unload-at-commit.md`, PR 2.** Same function; the three reads stay before the ask. Whichever lands later keeps both.
- **`#11-frame-cannot-navigate-itself`.** Two rows of §1 end with "the shell takes no navigation request from a frame". That PR's plan takes their cells: a `location` component setter on `about:srcdoc`; and `location.href = '#x'` in a `srcdoc` document, which navigates the frame to the base's URL with that fragment.

## §6. Cells

The parent is `https://parent.example/dir/page?q#f` unless the cell says otherwise. A frame's script writes its result into an attribute, which the test reads with `probe_attr`; or the test reads the recorded requests.

| Cell | Input | Expected | Mutants it kills |
|---|---|---|---|
| b1 | `srcdoc`: `document.URL`, `documentURI`, `location.href`, `.protocol`, `.origin`, `.pathname`, `.host` | `about:srcdoc` three times, `about:`, `null`, `srcdoc`, empty | the arm passes another URL |
| b2 | `srcdoc`: `document.baseURI`, `a.href` of `x` | the parent's URL; `https://parent.example/dir/x` | the component is not written; written after the scripts |
| b3 | `srcdoc`: `fetch('x')`, `new Request('x').url`, `Response.redirect('x')`, `new EventSource('x').url` | all on `https://parent.example/dir/` | the URL changes and the component does not come with it |
| b4 | `srcdoc` with `<base href="sub/">`: `baseURI`, `fetch('x')`, `base.href`; then remove the `base` | `…/dir/sub/`, `…/dir/sub/x`, `…/dir/sub/`; the parent's URL | the freeze uses `about:srcdoc` |
| b5 | b1 to b3 with `sandbox="allow-scripts"`, and with `credentialless` | the same values; `runtime.origin()` is opaque | the origin is computed from the URL; the base is dropped with the origin |
| b6 | `srcdoc` without `sandbox`: write `localStorage`, read it in the parent | the value; `runtime.origin()` is the parent's | the origin is computed from `about:srcdoc` |
| b7 | the parent calls `pushState(null, '', '/new/p')`, then inserts a `srcdoc` frame | `baseURI` is `https://parent.example/new/p` | the snapshot reads the shell's `pipeline.url` |
| b8 | a `srcdoc` frame; in a later task the parent's `pushState`; then `fetch('x')` in the frame | on `/dir/` | a live link to the parent |
| b9 | `loading="lazy"` `srcdoc`; `pushState` before it resumes | the base at the resume | the values are stored with the pending entry |
| b10 | `srcdoc`: `pushState` with `'about:srcdoc#a'`, `''`, `'/x'`, `'#a'` | works; works; "SecurityError"; "SecurityError" | the check is given the base |
| b11 | `srcdoc`: set `document.cookie`, then read it; read the parent's jar | the empty string; the jar is as before | `document.cookie` is given the base or the referrer source |
| b12 | b11 with `sandbox="allow-scripts"` | the same, and nothing is thrown: cookie-averse comes first (§3.1.4) | the order of the two tests is turned |
| b13 | `srcdoc`: `fetch('x')`; the request's `Referer` | the parent's URL without its fragment | the source is `current_url`; the component is missing |
| b14 | the `Referer` of `fetch('x')` in: a sandboxed `srcdoc` frame; a sandboxed frame loaded from a URL; an `about:blank` frame; a dedicated worker of the top document | none; none; none; as on main | B4 is left out; it is applied in a worker; `about:blank` gets the component |
| b15 | a worker made in a `srcdoc` frame of an `https:` page, and of an `http:` page: `self.isSecureContext` | true; false | the flag comes from `about:srcdoc`; it is constant |
| b16 | a frame loaded from `https://other.example/` in a page at `http://parent.example/`: the same flag. The frame is in a thread: its worker is made from a `data:` URL, posts the flag to the frame, the frame posts it to its parent, and the test reads the post with `capture_routes`. If the harness cannot start a worker in a frame thread, the cell is two seam tests and the PR says so: the state that `make_out_of_process_entry` builds has the top's URL, and a VM whose Document has that component answers false | false | only `about:` frames get the component |
| b17 | the thread's `handle_navigate` with a build that fails, then with one that succeeds | both Documents have the `TopLevelCreationUrl` of the first | the error document drops the value; the thread takes its own URL |
| b18 | an error document in an in-process frame | `current_url` is `about:blank`; it has `TopLevelCreationUrl` and neither of the other two components | the error document gets the parent's base or referrer source |
| b19 | `srcdoc` in an `https:` page: `navigator.serviceWorker.register('sw.js')` | rejects with "SecurityError" | the same-origin test is given the base |
| b20 | `srcdoc`: the `url` of a storage change it makes | `about:srcdoc` | the event is given the base |
| b21 | a `ContentState` whose pipeline is a `srcdoc` document built by `load_iframe`, with a `srcdoc` frame in it, loaded through `try_load_iframe_entity` (so through `build_load_context` and the snapshot) | the child's URL is `about:srcdoc`; its base is the outer page's URL, and its referrer source too; its `TopLevelCreationUrl` is the outer page's | the parent's `about:srcdoc` is handed down as base or as referrer source |
| b22 | VM, a Document with the URL `about:srcdoc` and `AboutBaseUrl`: `new DOMParser().parseFromString('<a href=x>', 'text/html')`, the `href` of its `a` | `x` is not resolved (§8.5.1 step 3) | the seed of the new document is the base |
| b23 | `elidex-dom-api`: clone a Document that has all three components | the clone has `AboutBaseUrl` only | a copy of one of the other two |
| b24 | VM, top documents at `https://a.example/`, `http://a.example/`, `http://localhost/`, and with no URL: the flag passed to a worker | true, false, true, true (Secure Contexts §3.2 step 1 for `about:blank`) | the reader calls another predicate |
| b25 | VM, a Document at `https://other.example/` whose `TopLevelCreationUrl` is `http://parent.example/`: `register('sw.js')` | rejects with "SecurityError" | `register` computes the flag from its own URL |
| b26 | `elidex-dom-api`: `is_secure_context` with a top-level creation URL `data:text/html,x`; `file:///x` | false (§8.1.3.5 step 2); true | step 2 is left out |

- Shell cells go into `content/iframe_document_url_tests.rs` (NEW). VM cells (b22, b24, b25) go into `tests/tests_api_base_url.rs`, which PR a makes. b23 and b26 go into the test module of `document_environment.rs`.
- `content_iframe_security_tests.rs` asserts `document.referrer` of a `srcdoc` document. It stays green: `compute_referrer` gets the same value under its new name.

## §7. Known differences that stay

| Difference | Receiver |
|---|---|
| `document.referrer` of a `srcdoc` document: HTML §7.5.1 step 20 sets it from the navigation's request, and a `srcdoc` navigation has none | `#11-referrer-policy` (a line) |
| The referrer source is a snapshot (§4.2) | `#11-referrer-policy` (a line) |
| A `srcdoc` document loads no external script, style sheet or image: `build_pipeline_interactive_shared` uses `prepare_inline_scripts` | `#11-srcdoc-external-resources-not-loaded` |
| `navigator.serviceWorker` exists outside a secure context, where `[SecureContext]` hides it; `register` rejects there. A Window has no `isSecureContext` | `#11-secure-context-window-interface-gating`, which reads `is_secure_context` from now on |
| The differences of PR a's §8 hold for `srcdoc` frames too: the scan's time, the creator's relative `base`, frames in frames | as named there |

## §8. The PR

| Commit | Content |
|---|---|
| 1 `feat(dom)` | `TopLevelCreationUrl`, its writer and reader; the fields of `PreEvalFrameState`, `PreEvalFrameInputs`, `NavigableFacts`; every frame and its error document; the thread's `handle_navigate`; cells b17, b18, b23 |
| 2 `fix(vm)` | `is_secure_context`, `url_is_potentially_trustworthy`; the `Worker` constructor and `register` call it; the two old predicates go; cells b15, b16, b24 to b26 |
| 3 `fix(vm)` | `SrcdocReferrerSource`, `referrer_source_url`, `VmInner::referrer_source`, B4; `parent_referrer_source`; cell b14 |
| 4 `fix(shell)` | the `Srcdoc` arm: `about_srcdoc_url`, `AboutBaseUrl`, `SrcdocReferrerSource`; the other cells |

- `PreEvalFrameState` is built at 12 sites and `PreEvalFrameInputs` at 3 (`git grep -nE 'PreEvalFrameState \{$' -- crates/shell`: 15 lines at `3a0da18bf`, of them the type and two signatures; `git grep -nE 'PreEvalFrameInputs \{$' -- crates/shell`: 5 lines, of them the type and an `impl`). `NavigableFacts` is built at 2 sites beside `top_level()` (`git grep -nF 'NavigableFacts {' -- crates/shell`: 4 lines, of them the type and an `impl`). None has a `Default`, so each must name the new fields.
- Hot paths: none. Neither style nor layout reads the two components, so `screen.rs` `Inputs` does not change.

**Text and comments.**

- `load_iframe` and `IframeSource` (`content/iframe/load.rs`): the comments on the `Srcdoc` arm cite *process the iframe attributes* 1.3. The comment in `content_test_support.rs` on the origin of `srcdoc` and blank frames is checked against B8.
- The note above `attach_default_referer` (`host/fetch/dispatch.rs`) is rewritten: it states B3 and B4 with their steps, and names `#11-referrer-policy` for step 8 only.
- The doc of the `referrer` field of `PreEvalFrameState` (`pipeline.rs`) and the comment in the thread's `handle_navigate` say which value is the referrer source and which is `document.referrer`.
- `url_is_secure_context`'s doc goes with the function; the comment at its call in `host/worker.rs` cites §8.1.3.5 steps 1.2.1, 2 and 3.
- `validate_registration` (`crates/api/elidex-api-sw/src/security.rs`): the comment "secure context required" names the caller's flag; `is_secure_context` leaves the crate's exports (`lib.rs`).
- `dom/tree_clone.rs`: the two rows of §4.1.
- The comment in `host/dom_parser.rs` that cites "§8.5.1 step 2" for the new document's URL cites step 3.

**File lengths** (`wc -l` at the base): `crates/core/elidex-ecs/src/components.rs` 843, `content/iframe/load.rs` 790, `pipeline.rs` 764, `content_iframe_security_tests.rs` 686, `host/fetch/dispatch.rs` 663, `host/worker_scope.rs` 521 (shrinks), `host/worker.rs` 513, `host/dom_parser.rs` 401, `host/navigation.rs` 391, `host/service_worker/container.rs` 382, `crates/api/elidex-api-sw/src/security.rs` 367 (shrinks), `content/iframe/thread.rs` 332, `content/iframe/types.rs` 210, `document_activation.rs` 190, `pipeline/error_document.rs` 157. None reaches 1000 with PR a's additions. `crates/core/elidex-plugin/src/origin.rs` has 973 and is not extended: the URL-level predicate is in `elidex-dom-api`.

**Risks.**

- An existing test may assert another URL inside a `srcdoc` frame, or another flag for a worker of a document with no URL (b24). The implementer lists each such test and changes it only if a row of §1 or a step of §3 says so.
- Commit 2 deletes two functions. After it, `git grep -n -e 'fn is_secure_context' -e 'fn url_is_secure_context' -- crates` finds one definition, in `document_environment.rs`; at the base it finds two (`security.rs`, `host/worker_scope.rs`).
