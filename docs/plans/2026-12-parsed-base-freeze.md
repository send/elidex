# The `base` element that the parser made (PR c1)

A slice of the landed umbrella `docs/plans/2026-12-document-base-url-umbrella.md` (program `#11-document-base-url`).

- Lane: DOM/form (L3). One PR. Base for code cites: `a47ac18ee`. Everything here was read, not run.
- What a page gets: in a page with a relative `<base href="/app/">`, the URLs that its scripts give to `fetch()`, `Worker`, `EventSource` and `history`, the `src` of its frames and the images of its inline style resolve against that base. With an absolute `base` they do so already.
- Closes no slot. No new reader: style sheets, scripts, images, links and forms stay as they are until PR d.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| D1 | The first `base` in tree order that has an `href` is frozen right after the parse. No other element is. | HTML §4.2.3: the frozen base URL is set when the element becomes the first one, and when the `href` of the first one changes. elidex parses a document in one step. |
| D2 | It is frozen against the document's fallback base URL, which the caller gives as an argument: the URL of the response after its redirects. | HTML §4.2.3 *set the frozen base URL* 2; §2.4.3 *fallback base URL* 2. |
| D3 | The bind of the VM does not write a frozen base URL that is there. | The bind is none of the two times of §4.2.3. |
| D4 | Nothing is written if no `base` has an `href`. | Umbrella P-2: the document's URL in `DocumentBaseUrl` would be a second home of it. |
| D5 | A change of an attribute other than `href` does not freeze again. | HTML §4.2.3: "its href content attribute is changed". |
| D6 | An `about:blank` or `about:srcdoc` frame keeps `set_about_base_url`. | It freezes against the about base URL already (§2.4.3 *fallback base URL* 1), before the first script. |

## §1. Where the value comes from

| Document | Freeze |
|---|---|
| loaded from a URL: the page, or a frame | `publish_document` (`crates/shell/elidex-navigation/src/loader.rs`), after `parse_body`, with `response.url` |
| built from a string with a URL and without an about base URL (tests) | `build_pipeline_interactive_shared` (`crates/shell/elidex-shell/src/pipeline.rs`), after its parse, with that URL |
| with an about base URL; an error document; a `DOMParser` document; a clone | as today |

**The URL is one value.** `publish_document` freezes with `response.url` and returns the same field as `LoadedDocument::url`; `build_pipeline_from_loaded_for_activation` gives that to `prepare_script_runtime`, which writes the VM's current URL with it. Nothing between the two changes it.

## §2. Coupled invariants

- **A. Written once.** A frozen base URL is written at the times of HTML §4.2.3. A later change of the document's URL does not move it.
- **B. The document's URL has one home** (umbrella P-2).
- **C. Base, URL and origin are three facts** (umbrella P-3). No test of an origin or of the document's URL takes the base.

| Pair | Where they meet | What holds |
|---|---|---|
| A × the bind | the bind freezes every `base` with `href` against `about:blank` | it skips an element that has the value, so the first one keeps its own; the others get what they get today |
| A × B | `pushState` in a page with a relative `base` | the frozen value stays, the document's URL moves; nothing copies one into the other |
| A × removal | the first `base` is removed | the second one becomes the first with the value of today's bind: an absolute one counts, a relative one answers with the document's URL. As before c1 |
| B × no `base` | `DocumentBaseUrl` is `about:blank` | `api_base_url` gives the document's URL, as today (D4) |
| A × C | a `base` that names another origin | the origin, the sandbox flags and *can have its URL rewritten* keep the document's URL |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.2.3 The base element | the two times | becomes the first in the parse; `href` changed | `freeze_parsed_base` (NEW), `BaseUrlMaintainer::handle` | ✗ (becomes the first by a removal: PR c2) | yes |
| WHATWG HTML §4.2.3 The base element | set the frozen base URL 2, 3 | parsed; failure; `data`, `javascript` | `compute_frozen_url` | ✗ (*Is base allowed for Document?*: PR e-min) | yes |
| WHATWG HTML §2.4.3 Document base URLs | document base URL 1; fallback base URL 2 | the first `base`; the document's URL | `publish_document` | ✗ (fallback 2 for a `base` that a script made: PR c2) | yes |

**Breadth**: K=1, M=3. One PR.

### §3.1 User-input touch audit

The `href` comes from the page and goes to the same URL parser as before, with another base. The readers and what they do with the result are unchanged.

## §4. Design

| Piece | Where |
|---|---|
| `freeze_parsed_base(dom, doc, fallback)` (NEW): finds the first `base` with `href` in the document's tree, not in a `template`; if there is one, writes its `BaseFrozenUrl` and derives `DocumentBaseUrl` | `crates/dom/elidex-dom-api/src/element/document_base.rs` |
| `initialize_base_url_for_document` keeps a `BaseFrozenUrl` that is there. Its rustdoc says so today | the same file |
| the Insert arm of `BaseUrlMaintainer::handle` still writes always: an inserted element is a new candidate | the same file |
| the AttributeChange arm returns if the name is not `href` | the same file |
| the two calls of §1 | `loader.rs`, `pipeline.rs` |

- *Is base allowed for Document?* is a branch of `compute_frozen_url`, which every write goes through. PR e-min gives it the policies; c1 leaves it as it is.
- `elidex-navigation` gets a dependency on `elidex-dom-api`: the algorithm has one home. `elidex-dom-api` does not depend on `elidex-navigation`.
- State: the components that exist. No new one. `vm/host/` changes only in one comment.
- The step number of *parseFromString* in the comments of `document_base.rs` (twice), `crates/script/elidex-js/src/vm/host/dom_parser.rs` and `crates/script/elidex-js/src/vm/tests/tests_dom_parser.rs` becomes 3. The comments in these files that name `#11-csp-base-uri` or `#11-document-url-real-navigation` name this program.

## §5. Tests

| # | Test | On main |
|---|---|---|
| 1 | The loader, then the bind: `<base href="/b/">` in a page at `/dir/page`; `new Request("x").url` is below `/b/`, also after `pushState` to another path | red |
| 2 | After a redirect to another directory, `<base href="b/">` is parsed against the final URL | red |
| 3 | The first `base` has no `href` and one is in a `template`: the next one counts | red |
| 4 | `base.target = "_blank"` keeps the value; `base.href = <absolute URL>` replaces it | red in its first half |
| 5 | A frame's `src` and an inline `background-image` take the relative `base`, and the image is asked for once | red |
| 6 | The first of two relative `base` elements is removed after `pushState`: the document's present URL answers | green, stays |
| 7 | No `base`: a relative URL follows `pushState` | green, stays |
| 8 | A `base` on another origin: `location.origin` and the origin test of `pushState` are as without it | green, stays |

Mutants: the bind overwrites (1 red); every `base` is frozen after the parse (6 red); a write without `base` (7 red); any attribute freezes again (4 red).

## §6. Known differences that stay

| Difference | Until |
|---|---|
| A synchronous script or a frame that comes before the `base` sees it, because scripts run after the whole parse. With an absolute `base` it is so today. No test fixes that value. | `#11-parser-blocking-script-execution` |
| A `base` that a script inserts, moves or changes to a relative `href` answers with the document's URL; so does one that becomes the first by a removal | PR c2 |
| `baseURI` of a document without `base`, the `href` of a `base`, and the `base` of a cloned Document | PR c2 |
| Style sheets, scripts, images, links and forms take the document's URL | PR d |

## §7. Other work on the same files; stop line

- The PR that gives `publish_document` the document's origin (HTML *muted errors*) changes the same function. It lands first; c1 is written on top of it. The base never supplies that origin (C).
- Speed: one more walk of the tree for each load, which stops at the `base`. The build of a large page without `base` is measured against main; the ratio of the medians is at most 1.05.
- Stop and re-plan at 100 production lines, or at an invariant that is not in §2.
