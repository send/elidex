# The policies of a document and `base-uri` (PR e-min)

A slice of the landed umbrella `docs/plans/2026-12-document-base-url-umbrella.md` (program `#11-document-base-url`), on top of PR c1 (`docs/plans/2026-12-parsed-base-freeze.md`).

- Lane: DOM/form (L3). Two PRs (§4). Base for code cites: c1's branch on `a47ac18ee`. Everything here was read, not run.
- What this PR adds: the `base-uri` directive is read when a `base` element is frozen.
- Closes no slot. It builds the document's CSP list where `docs/plans/2026-09-ibp-sandbox.md` puts it (F19); that program's N3 and N6 then use it, and this PR re-points their rows and J8.

## §0. What this decides

| # | Decision | Basis |
|---|---|---|
| D1 | A Document has one CSP list, the component `DocumentCspList` (NEW) on it. It holds whole policies, not the value of one directive. | HTML §7.1.7; F19 of the sandbox program. A second directive then needs a check and no other home. |
| D2 | Three writers fill it. The one that creates the document writes the list with the root: the response's headers, or the copy that a local document takes (J3 of the sandbox program). The step after the parse only adds the policies of the `meta` elements. The check reads the list only. | HTML §7.1.7, §4.2.5; CSP3 §2.2.2. |
| D3 | An `about:blank` document takes a copy of its initiator's list, taken when the navigation starts. An `about:srcdoc` document takes a copy of its parent's, taken when the navigation params are made, before the old document unloads. A policy that the giver gets later does not reach it. The two are two inputs, also while parent and initiator are the same document. | HTML §7.1.7 *determine navigation params policy container* 2 and 3, *clone a policy container*; §7.4.5 *create navigation params from a srcdoc resource* 6. |
| D4 | The list is its policies and a self-origin. A document that a navigation makes always has one, also with no policy, and a copy keeps the self-origin. | CSP3 §2.2, §2.2.2 step 4: the `'self'` of a local document with an opaque origin is that of the list it took. |
| D5 | The first `base` of the parse is checked against the policies that come before it in tree order. A write after the parse is checked against the whole list. | HTML §4.2.3 freezes when the element becomes the first one; §4.2.5 enforces a `meta` when it is inserted. elidex parses in one step, so the order of the tree stands for the time. |
| D6 | A policy whose disposition is "report" is kept in the list and blocks nothing. | CSP3 §6.3.1.1 step 2.4.4. |
| D7 | There is one parser of a policy and one matcher of a source expression. `frame-ancestors` uses the matcher from here on, and the parser from N3. | CSP3 §2.2.1, §6.7.2.8; J8 of the sandbox program. |
| D8 | The step after the parse is one function, and every entry that parses a document calls it once: a response, a string with a URL, a string without one. | A `meta` counts in each of them. |

## §1. Which document takes which list

| Document | List |
|---|---|
| loaded from a URL: the page, or a frame | the response's headers, then its `meta` elements |
| a frame's `about:srcdoc` | the parent's copy, then its own `meta` elements |
| a frame's `about:blank` | the initiator's copy |
| built from a string, with a URL or without one | an empty list with the origin of its URL, else an opaque one, then its `meta` elements |
| the error document that the engine makes | an empty list |

- Each `about:` document is made by `load_iframe` (`crates/shell/elidex-shell/src/content/iframe/load.rs`) from the parent's content thread: by the attributes, or by a link of the parent that names the frame. `try_load_iframe_entity` takes the initiator's copy at its start, beside `creator_base_url`, and reads the parent's list where it builds the load context after the question of the unload. The initial `about:blank` of a frame takes that of its creator. A navigation that a frame starts itself has the frame's document as its initiator: its caller gives `creator_base_url` and `initiator_csp_list` as a pair.
- **No local document comes from the session history.** A frame has no entries of its own (`#11-frame-has-no-session-history-entries`), and a top-level `about:` URL makes no document (`document_scheme`). Step 1 of the algorithm is N6's (D-h of the sandbox program).

## §2. Coupled invariants

- **A. One list per Document**, and one reader of it for each directive.
- **B. A frozen base URL is written at the times of HTML §4.2.3** (c1), and each write is checked.
- **C. A copy is a copy**: giver and taker do not share the list.
- **D. The document's URL has one home** (umbrella P-2).

| Pair | Where they meet | What holds |
|---|---|---|
| A × B | `compute_frozen_url`, which every write goes through | it takes the list as an argument, so no caller can leave it out |
| A × the parse | `meta` elements before and after the first `base` | the policies of the `meta` children of `head` before it are added, the `base` is frozen, and the other ones are added for later writes (D5) |
| B × a later policy | a `meta` after the frozen `base` | the frozen value stays: §4.2.3 does not freeze again for a policy |
| B × D | a blocked `base` in a document that was loaded from a URL | in the parse it is frozen to the fallback, the URL of the response; a later `pushState` does not move it. The fallback of a write after the parse is PR c2's |
| B × the first one | a blocked `base` is still the first one | the next `base` does not count: the document base URL is the frozen one of the first |
| A × C | a `srcdoc` document adds a `meta` | it is added to the copy |
| C × the time | the giver gets a policy while the frame loads | before the navigation params of a `srcdoc` are made it counts, after it not; for `about:blank` the start of the navigation is the limit |
| A × the origin | a sandboxed `srcdoc` with `'self'` in its own `meta`, whose parent has no policy | the self-origin of the empty list that it took, not the document's opaque origin (D4) |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §4.2.3 The base element | set the frozen base URL 3 | blocked | `compute_frozen_url` | ✓ | yes |
| WHATWG HTML §4.2.5 The meta element | content security policy state 1–5 | not a child of `head`; no content; three directives removed | `add_meta_policies` (NEW) | ✗ (the other writers: PR e) | yes |
| WHATWG HTML §7.1.7 Policy containers | determine 1–5 | history; srcdoc; local; response; new | `try_load_iframe_entity`, `publish_document` | ✗ (1: N6 of the sandbox program; the other members: their own programs) | yes |
| CSP3 §2.2.1 Parse a serialized CSP | 1–4 | not ASCII: that directive alone is dropped; a duplicate: the first counts; an unknown name is kept | `CspPolicy::parse` (NEW) | ✓ | yes |
| CSP3 §2.2.2 Parse response's Content Security Policies | 1–4 | each line and each part at a comma; report-only; empty | `CspList::of_response` (NEW) | ✓ | yes |
| CSP3 §6.3.1.1 Is base allowed for document? | 1–3 | no directive; matches; "enforce"; "report" | `CspList::allows_base` (NEW) | ✗ (2.4.1 to 2.4.3, the report: PR e) | yes |
| CSP3 §6.7.2.7 Does url match source list in origin with redirect count? | 1–5 | empty; `'none'` alone; `'none'` with others | the matcher | ✓ | yes |
| CSP3 §6.7.2.8 Does url match expression in origin with redirect count? | 1–4 | `*`; scheme; host; `'self'` | the matcher, with the count 0 also after a redirect of the response | ✓ | yes |
| CSP3 §6.7.2.9 scheme-part matching, §6.7.2.10, §6.7.2.11 | all | as `frame-ancestors` has them | moved | ✓ | yes |
| CSP3 §6.7.2.12 path-part matching | 1–9 | empty; `/`; exact; prefix | the matcher | ✓ | yes |

**Breadth**: K=2, M=10.

### §3.1 User-input touch audit

Header values and the `content` of a `meta` come from the page. They are split and compared, never run. An expression that fits no grammar matches nothing. A path is split at `/` first, and then each piece is percent-decoded and compared as bytes, with its case.

## §4. Design

| Piece | Where |
|---|---|
| `csp.rs` (NEW) with `CspList`, `CspPolicy`, `CspList::of_response`, `CspList::add_meta_policy`, `CspList::allows_base` (all NEW) | `crates/core/elidex-plugin/src/` |
| `DocumentCspList(CspList)` (NEW) | `crates/core/elidex-ecs/src/components.rs` |
| the step after the parse: c1's `freeze_parsed_base` becomes `finish_parsed_document` (NEW). It takes the fallback, adds the `meta` policies to the list and freezes the first `base` between them. `set_about_base_url` freezes by the same rule | `crates/dom/elidex-dom-api/src/element/document_base.rs` |
| the write with the root: `publish_document` (the headers' list, with the origin of the final URL) and the three functions that parse a string | `crates/shell/elidex-navigation/src/loader.rs`, `crates/shell/elidex-shell/src/pipeline.rs` |
| the copies: one field for the initiator's and one for the parent's in the load context; the one that the source needs goes through `PreEvalFrameState` | `crates/shell/elidex-shell/src/pipeline.rs`, `content/iframe/` |

- **Two PRs.** PR A, which changes no answer and does not need c1, has two steps. (1) The `frame-ancestors` part of `origin.rs` (956 lines) moves to `csp.rs`, as it is; only `default_port` gets a wider visibility and `lib.rs` other re-exports. (2) `frame-ancestors` goes onto the shared matcher. No test of `frame-ancestors` or `X-Frame-Options` changes. PR B, on top of c1 and A, is (3): the list and `base-uri`.
- The matcher takes scheme, host, port and path. A URL gives all four; the origin of an ancestor gives the path `/`.
- Step (2) keeps every answer of `frame-ancestors`; N3 moves the directive onto the parser, and nothing new uses its own reader.
- A `DOMParser` document and a clone are PR e's.
- `vm/host/` changes nothing.

## §5. Tests

| # | Test |
|---|---|
| 1 | Parser: a comma in a header, two header lines, a duplicate directive, an empty policy, a token that is not ASCII, report-only |
| 2 | Matcher, each with its expected answer: an empty list; `'none'` alone and with another one; `*` and `https://*` with an IP address; `*.a.test`; a default port and an explicit `:80`; a path with and without `/` at its end, with other case, with `%2F` in a piece; `'self'` with an upgrade to `https` and with `blob:` |
| 3 | At `/old/p`, a header with `base-uri 'none'` and `<base href="/b/">`: a relative URL of `Request` is below `/old/`, also after `pushState` to `/new/p`; with `'self'` below `/b/` |
| 4 | The same with a `meta` before the `base`. A `meta` after it does not change the frozen value, and it applies to an absolute `href` that a script sets later |
| 5 | A `meta` in `body`, in a `template`, without `content` or with an empty one adds no policy; its `report-uri`, `frame-ancestors` and `sandbox` are taken out; a comma in it does not make two policies |
| 6 | Two policies: both must allow. Report-only: the `base` counts, and `X-Frame-Options: DENY` still decides beside a report-only `frame-ancestors` |
| 7 | A refused first `base` and an allowed second one: the second one does not count |
| 8 | A `srcdoc` by the attribute; an `about:blank` by the attribute and by a link that names the frame, seen with a `base` that is inserted later; a frame from a URL takes only its own |
| 9 | A sandboxed `srcdoc` with `'self'`: with the policy of the parent, and with a parent without any policy and a `meta` of its own |
| 10 | A `meta` of the `srcdoc` document does not reach the parent's list. The two inputs differ: `srcdoc` has the parent's list, `about:blank` the initiator's |
| 11 | A document from a string without a URL: a `meta` before an absolute `base`, and the same with a `base` that is inserted later |
| 12 | Every test of `frame-ancestors` and `X-Frame-Options` is unchanged and green after step (1) and after step (2) |

Mutants: a later write without the list (4); the copy left out (8); the document's origin as self-origin (9); an empty list dropped (9, second half); one point of time for both copies (10); all `meta` policies before the freeze (4); the path ignored (2).

## §6. Left to other PRs

| Work | PR |
|---|---|
| the other writers of the list (HTML §4.2.5, CSP3 §3.3) | e |
| the report of a violation, for both dispositions | e |
| a `DOMParser` document and a clone | e |
| other directives: each adds its check on the same list | its own program |

## §7. Other work; stop line

- The sandbox program: the parser and the home of F19 are made here, with its names. N3 brings the steps of `frame_ancestors_check` on the parser. N6 brings the sandbox flags, `frame-ancestors` over F19 and the history (D-h). This PR changes their rows and J8 in `docs/plans/2026-09-ibp-sandbox.md`.
- Speed: the walk to the first `base` is c1's. The `meta` elements are read among the children of `head` only, which is the condition of the pragma, so the rest of the tree is not walked. The build of a large page is measured against main; the ratio of the medians is at most 1.05.
- Stop and re-plan at 350 production lines of PR B, or at an invariant that is not in §2.
