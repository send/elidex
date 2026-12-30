# The `base` element in the loader, links and forms (PR d)

A slice of the landed umbrella `docs/plans/2026-12-document-base-url-umbrella.md` (program `#11-document-base-url`), on top of PR c1 (`docs/plans/2026-12-parsed-base-freeze.md`) and PR e-min (`docs/plans/2026-12-base-uri-at-the-freeze.md`).

- Lane: DOM/form (L3). One PR. Base for code cites and counts: `abd071294`. The plan was written from reading; the PR text has what was run.
- What a page gets: in a page with `<base href>`, its style sheets, scripts, images, links and form actions resolve against that base, as its `fetch()` calls do.
- Closes no slot.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| D1 | Every reader asks the one function `api_base_url`. | Umbrella P-1. |
| D2 | A style sheet, a script or an image whose element the parser created before the `base` that gives the document its base URL resolves against the document's fallback base URL; every other one against `api_base_url`. | HTML §2.4.3; §4.1 below. |
| D3 | The manifest link resolves against `api_base_url`, wherever its element is. Which link counts does not change here. | HTML §4.6.8.11: for an application that is not installed the time is the user agent's choice. elidex finds the link when the parse has ended. |
| D4 | A link and a form's action resolve against `api_base_url` at the time of the activation or the submission. | HTML §4.6.5 *follow the hyperlink* 4; §4.10.22.3 step 14. Both are relative to the node document. |
| D5 | An empty form action is the document's URL, not the base. | HTML §4.10.22.3 step 13. |
| D6 | A URL that the shell takes from the VM is parsed without a base. | Umbrella §1.1, C3: the VM parsed it at the step of the call. |
| D7 | Images that one load fetches are one group, whatever base each has. The group shares the work and the failure of a URL. | One fetch for one URL; what holds today for the images of one base (`ParsedImageBatch`). |
| D8 | The inherited base is set and the first `base` is frozen in one function, once for each document, before a script is prepared or a resource is fetched. Every entry that makes a document from a parse calls it: a response, `srcdoc`, a string. | HTML §4.2.3 *immediately*; §4.12.1.1 parses `src` when the script is prepared, and a failure there is an `error` event. |

## §1. The readers

| Reader | Today | After |
|---|---|---|
| scripts of a document that is built without a network: `prepare_inline_scripts`, the same file, and its three callers in `crates/shell/elidex-shell/src/pipeline.rs`. Only the failure of the parse is asked for | none, the about base URL, or the document's URL, by the caller | `ParserBases::for_element` (NEW) |
| style sheets, scripts, images: `publish_document` (`crates/shell/elidex-navigation/src/loader.rs`) | `response.url` | `ParserBases::for_element` (NEW), D2 |
| the manifest link: `extract_manifest_url`, the same file | `response.url` | `api_base_url` |
| the same URLs in a log: `display_reference`, three calls in `loader.rs` and two in `crates/shell/elidex-navigation/src/image_requests.rs` | the base of the fetch | the base of the fetch |
| a link: `perform_link_default_navigation` (`crates/shell/elidex-shell/src/content/link_nav.rs`), and the click in the window without tabs (`crates/shell/elidex-shell/src/app/events.rs`) | `pipeline.url` | `pipeline.api_base_url()`, after the listeners of the click |
| a form's action: `navigate_submission` (`crates/shell/elidex-shell/src/content/form_input.rs`) | the VM's document URL | `pipeline.api_base_url()`, after the `submit` event; the empty action is the VM's document URL, as today. The form is still in the page then |
| `location` and `window.open`: `handle_navigation` in `crates/shell/elidex-shell/src/content/drain_host.rs` and in `crates/shell/elidex-shell/src/app/drain_host/host.rs`, `route_window_opens` in `crates/shell/elidex-shell/src/content/navigation.rs` | `pipeline.url` as a base | no base (D6) |
| push and replace: `apply_push_replace_state` in `crates/shell/elidex-shell/src/content/navigation.rs`, `resolve_state_url` in `crates/shell/elidex-shell/src/app/navigation.rs` | the same | no base; their origin test keeps the document's URL |

The background images of the first cascade, frame sources and the VM's readers call `api_base_url` since PR a.

**An error document** has no URL in the shell and `about:blank` in the VM, so `api_base_url` answers `about:blank`. It has no link, form or script, so nobody asks.

**A pipeline that is built from a string without a URL** exists in tests only. Its base changes from none to `about:blank`: a relative reference fails as before, and `#x` now gives `about:blank#x`.

## §2. Coupled invariants

- **A. Each reader's time.** A reader takes the base that holds at the step at which its processing model reads it.
- **B. Base, URL and origin are three facts** (umbrella P-3). No check of an origin or of the document's URL takes the base.
- **C. No reader gets worse** (umbrella P-5). A document without `base` sends the same requests in the same order as before, without exception. What would change such a page is not in this PR (§7).
- **D. One fetch for one URL** in a load, and one outcome for all who asked.

| Pair | Where they meet | What holds |
|---|---|---|
| A × B | `<a href="#x">` in a page with a `base` on another path | the URL is the base's with `#x`. The test for a navigation inside the document compares it with the document's URL, so it is a real navigation (HTML §7.4.2.2) |
| A × B, forms | an empty `action` | the document's URL is taken before the base is asked for (D5) |
| A × C | an `img` before the `base` | keeps the document's URL, as today (D2). No element takes a `base` that was created after it |
| A × D | two images, one before the `base` and one after it, that resolve to one URL | one row in the document's image table; the base is a property of the image and not of the group (D7) |
| B × C | a `base` that names another origin | the frame's origin, the sandbox flags, the test of `pushState`, the address and the history keep the document's URL; only the parse takes the base |
| A × C, `srcdoc` | the about base URL is set after the scripts are prepared today | the step moves before them (D8). The preparation gets the same base as before in a document without `base`, and its first cascade reads the about base URL |
| B × D | the muted errors of a script (`TextDestination::Script`) | they compare the script's response with the document's origin, which is an argument of its own and does not come from the base |
| C × D | a page without `base` | `ParserBases` has one base and no element has a mark, so the images are the same group in the same order |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.2.4.3 Fetching and processing a resource from a link element | create a link request 2, 3 | parsed; failure | `publish_document` | ✓ | yes |
| WHATWG HTML §4.6.8.11 Link type "manifest" | the time of the fetch; the first element | not installed | `extract_manifest_url` | ✗ (the first element: `#11-link-resource-first-of-kind-selection`) | yes |
| WHATWG HTML §4.12.1.1 Processing model | prepare the script element, the parse of `src` | parsed; failure | `publish_document`, `prepare_inline_scripts` | ✓ | yes |
| WHATWG HTML §4.8.4.3.5 Updating the image data | the parse of the selected source | `src` | `load_images`, `bind_parsed_image` | ✗ (`srcset`, `picture`: not implemented) | yes |
| WHATWG HTML §4.6.5 Following hyperlinks | follow the hyperlink 4, 5 | parsed; failure | `perform_link_default_navigation`, `app/events.rs` | ✓ | yes |
| WHATWG HTML §4.10.22.3 Form submission algorithm | 13, 14, 15 | empty; parsed; failure | `navigate_submission` | ✓ | yes |

**Breadth**: K=1, M=6. One PR.

### §3.1 User-input touch audit

- The `href`, `src` and `action` attributes go to the same URL parser as before; only the base changes. The base itself passed *Is base allowed for Document?* at its freeze (PR e-min).
- What follows a parse is unchanged: the scheme test `nav_scheme_allowed`, the sandbox tests of links and forms, the origin test of `pushState`, the framing check. None of them takes the base (B).

## §4. Design

### §4.0 The step between the parse and the scripts

`finish_parsed_document(dom, document, about_base_url: Option<Url>, document_url)` takes over what `set_about_base_url` does: it writes the about base URL where there is one, enforces the policies of the `meta` elements and freezes the first `base`, against the about base URL or else the document's URL. `set_about_base_url` goes away as an entry of its own.

- `publish_document` and the three builds in `pipeline.rs` call it right after the CSP list is written. `build_pipeline_interactive_shared` takes the about base URL out of `PreEvalFrameState` for it, and `prepare_script_runtime` sets none. No caller chooses a fallback.
- `prepare_inline_scripts` takes the document's URL in place of a base and makes the `ParserBases` of §4.1 itself. `resolve_scripts` gives its callback the element.

### §4.1 Which base an element of the parse takes

- **Style sheets and scripts.** Their URL is parsed when the element is connected, or at the script's end tag. At that moment a `base` that comes later does not exist.
- **Images.** HTML §4.8.4.3.5 parses a plain `src` when the element is inserted (step 7.2), to look among the available images, and once more in a microtask (steps 8 and 14), whose URL is the one that is fetched. HTML leaves open whether a `base` that follows is parsed by the second time: a script's end tag forces a checkpoint, else the end of the parser's task does, and where the task ends is the user agent's choice. So "the `base` does not exist yet" is an answer that HTML allows, and one rule serves the three kinds: the time at which the parser creates the element.
- **The parser records it, on the element.** Only the parser knows the order in which it created the elements. `CreatedBeforeBase` (NEW, a marker component in `elidex-ecs`) is on each element that the parser of a document created before the `base` that counts. That `base` is `EcsDom::first_base_with_href` (NEW), which *set the frozen base URL* and the document base URL ask too.
- **One writer.** Both backends keep their elements in the order of creation and give them to `mark_created_before_base` (NEW, `crates/dom/elidex-html-parser-strict/src/result.rs`) at the end of the parse, as they give the scripts to `ParsedScripts`. The strict backend has the entities; the tolerant one takes the order from html5ever's calls of `create_element`. Without a `base` in the markup nothing is marked.
- **`ParserBases`** (NEW, `crates/dom/elidex-dom-api/src/element/parser_bases.rs`) holds the fallback base URL (the about base URL, else the document's URL) and `api_base_url`. `for_element(dom, element)` gives the first for an element with the mark and the second for every other one. It is a value on the stack of one load, made after `finish_parsed_document`.
- **An element in a declarative shadow tree** is like any other: its own creation counts.
- **No script runs during the parse** here: the loader resolves all resources when the parse has ended, and then the scripts run. A `base` that a script adds or changes is PR c2's, and no later change of the tree writes the mark.

### §4.2 Images: the group and the base come apart

`ParsedImageBatch` holds one base for all its images, and the address of that allocation is also what tells the group of a failed row. With two bases in one load these are two facts.

- `ParsedImageBatch::new(document)` makes the identity of the group (an `Arc<()>`, as `ImageAttempt` has one).
- `EcsDom::bind_parsed_image` takes the base as an argument, `&Arc<Url>`. The two bases of a load are two allocations, which the rows share; no row holds an expanded URL.
- A row of a parsed image holds its base, its source and its group; a row of a background has no group. Three places use the address of the base as the group today: the search for a failed row, its entry when it fails, and its release with the last user. All three take the group, with the hash of the URL and the comparison of the whole URL after it. A living row is found by the resolved URL, as today.
- `Parsed` (`image_requests.rs`) asks `ParserBases` for each source at `inspect`, at a retry, and for its logs. A reference that does not parse is logged once for each base, because it can fail with one and not with the other.

### §4.3 The shell

`parse_nav_url(base: &Url, reference)` serves links and forms. `resolve_nav_url(reference)` takes only the string, for what the VM gives. The signatures change, so a call that gives a base from another source does not compile.

### §4.4 Layering

The mark of §4.1 is in `elidex-ecs`, its writer in the parser and its reader in `elidex-dom-api`; the group is in `elidex-ecs`; the loader and the shell call them. `vm/host/` does not change.

## §5. The commands of the umbrella

At `abd071294`: Z3 7 lines, Z4 6 lines; Z4 reads single lines, and the script's fetch gives `&response.url` on a line of its own as the seventh. After this PR both are 0. The lines of C4 that stay are the document's URL, the argument of the step after the parse, the origin of its policies, the logs, and the URL of a fetched resource. The PR text shows the numbers at its head.

## §6. Tests

Red without the change, in the loader's tests with a recording network and in the shell's content tests:

1. `<base href="/b/">` in the head: the requests of a style sheet, a script and an image go below `/b/`, and the manifest URL is there. The same with an absolute `base` on another origin.
2. One element of each kind before the `base` and one after it: the first against the document's URL, the second against the base. The manifest link before the `base` takes the base.
3. After a redirect to another directory a relative `base` and its style sheet are parsed against the final URL.
4. An image before the `base` and one after it that resolve to one URL: one request; when it fails, both have failed. In `elidex-ecs`: a source with the other base joins a row of its group that has failed already; a new group with the same base allocation tries again; the last user of a failed row takes its entry away.
5. One source string before and after the `base` gives two URLs and two requests; the retry of a row gives the URL of that row (a direct test of the retry's return value, one row for each base).
6. A click on a relative link and on `#x`, and a form with a relative action, in a page with a `base`.
7. A script changes the `base` in a `click` listener to an absolute URL: the link takes the new one. The same in a `submit` listener.
8. A document from a string and an `srcdoc` frame, each with an absolute `base` and a script `src=x` after it: no `error` event from the parse. In frames whose parent has a base that parses no relative URL, a script before an absolute `base` gives an `error` event, and one after it, in another frame, gives none; an inline `background-image` of the first cascade takes the `base`.
9. The same script source in two declarative shadow trees, one before the `base` and one after it: two URLs.
10. Both backends mark the same elements, and none in a document without a `base`. An element does not take a `base` that was created after it, in the parser and in the requests of a load.

Green before and after:

11. An empty action in a page with a `base` gives the document's URL.
12. A `base` on another origin: `location.origin` and the address are as without it; `pushState` takes a URL of the document's origin and refuses a relative one that resolves to the other origin.
13. A page without `base`: the list of requests is the same, in the same order.
14. A `base` whose frozen base URL is the fallback base URL (HTML §4.2.3, set the frozen base URL, step 3): every reader takes the document's URL.
15. An external style sheet that was redirected resolves its own relative images against its own final URL; a `style` attribute and a `style` element against the base; `url(#id)` stays in the document.
16. `location.href = "x"` and `window.open("x")` with a `base`: one parse, in the VM; the shell gets the same URL.

Mutants: no element is marked; every element is marked; the order is the one of the finished tree; one backend does not mark; the empty action takes the base; a group for each base; the scripts are prepared before the step of §4.0.

## §7. Known differences that stay

| Difference | Until |
|---|---|
| A relative `href` of a `base` that a script inserts or changes is parsed against `about:blank`, so `api_base_url` gives the document's URL | PR c2 |
| Which manifest link counts: the first in tree order, also when it has no `href` or one that does not parse | `#11-link-resource-first-of-kind-selection` |
| A click on `<a href="">` does nothing; by HTML §4.6.5 it is a link to the empty reference | a PR of its own |
| The encoding of the parse | PR f |
| A synchronous script between a resource and a later `base` can see the resource before that `base` exists, and can remove, change or insert elements before a later resource is resolved. The loader resolves all resources before the first script runs. | `#11-parser-blocking-script-execution` |

## §8. Stop lines and speed

- Files shared with work in flight: `loader.rs` (the MIME types of resources), `document_base.rs` (the scripts that are skipped), `form_input.rs` (the checked state at the reader), `pipeline.rs` and `content/navigation.rs` (the turns of a frame's load). Whichever lands later adapts.
- Stop and re-plan at 450 production lines, the parser's order included, or at an invariant that is not in §2.
- **Speed.** The load of a large page with many images and no `base` is measured against main, with one fixture and from the same start to the same end; the ratio of the medians is at most 1.05. A second page with a `base` in the head is reported.
