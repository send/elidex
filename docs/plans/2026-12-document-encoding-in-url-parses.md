# The document's encoding in *encoding-parse a URL*

PR **f** of `docs/plans/2026-12-document-base-url-umbrella.md` (§5). Its two open decisions are the home of the encoding and which readers *encoding-parse* and which only *parse*. This plan takes both.

What a page gets: on a page in Shift_JIS, EUC-JP, windows-1252 or another legacy encoding, a link, form action, image, frame or script-made request whose query holds non-ASCII characters asks for the URL that the page's author wrote for that encoding. `document.characterSet` names the encoding the page was decoded with.

## §0. The change

1. The encoding of a Document (DOM §4.5) is one component on the Document, `DocumentEncoding` (NEW), in `elidex-ecs`. It holds the encoding itself. A Document without it has UTF-8, the default of DOM §4.5.
2. The query rule of the URL parser (URL §4.4, query state, with URL §1.3 *percent-encode after encoding*) is one method, `DocumentEncoding::parse_url` (NEW). The external classic scripts have this rule for themselves today (`encode_query` in `crates/dom/elidex-script-element/src/external.rs`); it moves, and they call the method.
3. A reader that *encoding-parses* takes one value, `UrlEnvironment` (NEW): the base URL and the encoding, read at the same step. A reader that only *parses* takes the base URL, as before.

Not taken:

- **The encoding as a second argument beside the base.** Then a caller can give one and forget the other, and a snapshot can hold two values of two times.
- **The label as a string.** Each reader would look the encoding up again, and a label that names no encoding would be a state to handle.
- **`ScriptEncoding` used as the document's encoding.** It is *the encoding a classic script falls back to* (HTML §4.12.1.1, step 25), which the `charset` attribute can replace. It keeps that meaning, and reads the document's encoding where there is no such attribute. It is no component any more.

## §1. The readers

The population is every production call of the function that gives the API base URL, of the loader's `ParserBases`, of `document_base_url` in a parse, and the freeze of a `base`. The commands at the head of the implementation: C1 to C5 of the umbrella's §1, and

`git grep -nP '^(?!\s*//).*(api_base_url|for_element|parse_with_base|compute_frozen_url)\(' -- crates/shell crates/script/elidex-js/src crates/dom/elidex-dom-api/src ':!*tests*'`

(control: `resolve_url` in `crates/script/elidex-js/src/vm/host/location.rs`).

### §1.1 Encoding-parse: they take the environment

| Reader | File | Spec |
|---|---|---|
| `Location`: `href`, `assign`, `replace` | `crates/script/elidex-js/src/vm/host/location.rs` | HTML §7.2.4 |
| `window.open` | the same `resolve_url` | HTML §7.2.2.1 |
| push and replace | `crates/script/elidex-js/src/vm/host/history.rs` | HTML §7.2.5, step 5.1 |
| `EventSource` constructor | `crates/script/elidex-js/src/vm/host/event_source.rs` | HTML §9.2.2 |
| `Worker` constructor | `crates/script/elidex-js/src/vm/host/worker.rs`, `crates/api/elidex-api-workers/src/validate.rs` | HTML §10.2.6.3 |
| XHR `open()` | `crates/script/elidex-js/src/vm/host/xhr/bindings.rs` | XHR §3.5.1, step 5 |
| a script element inserted by script | `crates/script/elidex-js/src/vm/host/script_execution.rs` | HTML §4.12.1.1 |
| a script of the parse | `crates/shell/elidex-navigation/src/loader.rs` | HTML §4.12.1.1 |
| `link` style sheets, the manifest link | `crates/shell/elidex-navigation/src/loader.rs`, `crates/shell/elidex-navigation/src/loader/link.rs` | HTML §4.2.4.3 |
| images | `crates/shell/elidex-navigation/src/image_requests.rs` | HTML §4.8.4.3.5 |
| a followed link | `crates/shell/elidex-shell/src/content/link_nav.rs`, `crates/shell/elidex-shell/src/app/events.rs` | HTML §4.6.5, step 4 |
| a form's action | `crates/shell/elidex-shell/src/content/form_input.rs` | HTML §4.10.22.3, step 14 |
| the `src` of a frame | `crates/shell/elidex-shell/src/content/iframe/load.rs` | HTML §4.8.5 |
| `href` and the getters of its URL components on `a` and `area` (*reinitialize url*) | `crates/dom/elidex-dom-api/src/element/href_accessor.rs` | HTML §4.6.3, with *set the url* of §4.6.4 |
| the freeze of a `base`, and its `href` getter | `crates/dom/elidex-dom-api/src/element/document_base.rs`, `crates/dom/elidex-dom-api/src/element/href_accessor.rs` | HTML §4.2.3: with the fallback base URL and *document's character encoding* |

A URL that the loader writes into a log (`display_reference`) is parsed the same way as the fetch that it reports.

### §1.2 Parse: they take the base URL, and UTF-8

| Reader | Spec |
|---|---|
| `Request` constructor, `fetch()`, `Response.redirect()`, the `Cache` methods that take a URL (`parse_url` in `crates/script/elidex-js/src/vm/host/request_response/mod.rs`) | Fetch §5.4, steps 3 and 5.1: *parsing* input with baseURL |
| `register` and `getRegistration` of a service worker | Service Workers, *register*, steps 4 and 6 |
| the `WebSocket` constructor | WebSockets §3.1, step 2. PR w gives it the base; the encoding stays UTF-8 there (URL §4.4, query state 1, says it again for `ws` and `wss`) |
| `importScripts`, and every other *encoding-parse* in a worker | HTML §2.4.2, steps 1 to 3: a worker has no Document, so UTF-8. PR g moves the base |
| URLs in a style sheet | css-values-4 §4.5: the encoding argument is omitted |
| the `search` setters of `Location`, `a` and `area` | HTML §7.2.4 and §4.6.3: *basic URL parse* with a state override and no encoding. The URL that they change was made by an *encoding-parse* |
| `URL`, `URL.parse`, `URL.canParse` | URL §6.1 |
| requests taken from the VM (`resolve_nav_url`) | no reader: the URL is parsed already |

### §1.3 Outside this PR

- The encoding of a **form's entries** (HTML §4.10.22.5, *selecting a form submission encoding*, `accept-charset`, the `_charset_` entry): `#11-form-entry-hidden-charset`. It reads the component that this PR adds.
- The `[ReflectURL]` getters (`img.src` and others): `#11-url-reflecting-attribute-getters-unresolved`, after c2. They take the same environment.
- HTML §13.2.3.2, step 6, the encoding of a same-origin container document as a guess for a framed document: the decoder has no such input. It changes what is decoded, not how a URL is parsed.
- `a.href` of an empty `href` attribute gives the empty string: the value of the base there is c2's.

## §2. Coupled invariants

| | Invariant |
|---|---|
| I1 | One home: the encoding of a Document is `DocumentEncoding` on it, or UTF-8 without it |
| I2 | One writer per Document: the loader, with the encoding the decoder used, before anything of the document is parsed as a URL; and the clone of a Document |
| I3 | The kind of the parse is seen in the type: an *encoding-parse* takes `UrlEnvironment`, a *parse* takes `Url` |
| I4 | Base and encoding are read at the same step, the one the spec gives to the reader |
| I5 | The rule of the query is in one method |

| Pair | Meeting point |
|---|---|
| I1 × I2 | the component is written in `publish_document` before `finish_parsed_document`, because the freeze of the first `base` reads it. A document made from a string (`srcdoc`, `about:blank`, `DOMParser`, a template's document) gets no component |
| I1 × clone | DOM §4.4, *clone a single node*, Document step 1, copies the encoding. `crates/core/elidex-ecs/src/dom/tree_clone.rs` copies the component beside `AboutBaseUrl` and lists it in the table at its head |
| I2 × I4 | the encoding never changes after the load, so a snapshot of it is right at every later step. The snapshot is for the base; the pair is one value so that no reader has to know this |
| I3 × worker | the VM's environment is the Document's in a Window with a bound Document, else the present base with UTF-8. The answer is made in one place (`crates/script/elidex-js/src/vm/host/navigation.rs`), so a worker reader and a Window reader that share code need no branch |
| I3 × `ParserBases` | an element that was created before the first `base` takes the fallback base, but the same encoding: `ParserBases` holds the encoding once and gives an environment per element |
| I4 × frame | *process the iframe attributes* parses `src` in the creator. The creator's base also travels on as the about base URL of the new document; the encoding does not, since the new document has its own |
| I5 × UTF-8 | for UTF-8, and for UTF-16 and *replacement*, whose output encoding is UTF-8 (Encoding §4.3), the method gives no override to the parser, so the usual case does what it does now |
| I5 × scheme | the URL parser itself applies the encoding only to a special URL that is not `ws` or `wss`. The method does not test the scheme |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.4.2 Parsing URLs | encoding-parse a URL 1 | default UTF-8 | `UrlEnvironment` (NEW) | ✓ | yes |
| WHATWG HTML §2.4.2 Parsing URLs | 2 | a Document | dom-api readers, loader, shell | ✓ | yes |
| WHATWG HTML §2.4.2 Parsing URLs | 3 | a settings object of a Window; of a worker | `VmInner::url_environment` (NEW) | ✓ | yes |
| WHATWG HTML §2.4.2 Parsing URLs | 4, 5 | the base; the parser | base as it is; `DocumentEncoding::parse_url` (NEW) | ✓ | yes |
| WHATWG HTML §4.2.3 The base element | set the frozen base URL 2; `href` getter 3 | — | `compute_frozen_url`, `effective_base_url` | ✓ | yes |
| WHATWG HTML §13.2.3.2 Determining the character encoding | result | BOM, transport, prescan, default | read only: `ParseResult::encoding` | ✓ | yes |
| WHATWG DOM §4.5 Interface Document | encoding; `characterSet`, `charset`, `inputEncoding` | name of the encoding | `GetCharacterSet` | ✓ | no |
| WHATWG DOM §4.4 Interface Node | clone a single node, Document 1 | encoding | `tree_clone.rs` | the encoding only | no |
| WHATWG URL §4.4 URL parsing | query state 1, 2 | UTF-8; non-special, `ws`, `wss`; other | the parser; the method | ✓ | yes |
| WHATWG URL §1.3 Percent-encoded bytes | percent-encode after encoding 7 | encodable; not encodable (`%26%23…%3B`) | the method | ✓ | yes |

**Breadth**: K=3, M=10. One PR.

### §3.1 User-input touch audit

The query of every URL that a page writes flows through the method. The bytes come from `encoding_rs`; the parser percent-encodes them. No byte reaches a host, a path or a fragment through the override, and the origin of the result is the same as with UTF-8. The checks on the result (scheme, origin, CSP) run on the parsed URL, as now.

## §4. The code

- `crates/core/elidex-ecs`: `DocumentEncoding` with `from_label`, `name`, `parse_url`, and `EcsDom::document_encoding(document)` (NEW), which gives UTF-8 without a component. The crate gets the workspace's `encoding_rs`, which is in the lock file already. The type is here because the clone of a node, in this crate, copies it.
- `crates/dom/elidex-dom-api`: `UrlEnvironment { base, encoding }` with `parse` and `base`; `url_environment(dom, document, document_url)` (NEW), built on `api_base_url`; `ParserBases::for_element` gives an environment. `GetCharacterSet` gives the name of the document's encoding. `characterSet` has a handler there, but the VM binds none of the three names of DOM §4.5: `characterSet`, `charset` and `inputEncoding` are bound to it, beside `compatMode` in `crates/script/elidex-js/src/vm/host/document.rs`.
- `crates/dom/elidex-script-element`: `ScriptEncoding` is a plain value; the field `document_encoding` of `ScriptOptions` holds the `DocumentEncoding`; `encode_query` goes.
- `crates/api/elidex-api-workers`: `resolve_worker_script_url` takes a parse result or a closure in place of the base, so that the crate needs no DOM type. Its same-origin check does not change.
- `crates/script/elidex-js`: `VmInner::url_environment` beside `api_base_url`. The VM only marshals.
- `crates/shell/elidex-navigation`, `crates/shell/elidex-shell`: the lines of §1.1. `PipelineResult` gets the environment beside `api_base_url`; `parse_nav_url` takes it.

No hot path is touched: `layout_reader.rs`, `screen.rs` and the frame loop read the base URL alone, as now.

## §5. Tests

Each is red on the parent commit unless it says *control*.

| | Case | Where |
|---|---|---|
| T1 | `parse_url`: Shift_JIS, windows-1252 with a character it lacks, ISO-2022-JP over several characters, UTF-16 as UTF-8; path and fragment stay UTF-8; `ws:` stays UTF-8 | `elidex-ecs` |
| T2 | a clone of a Document keeps the encoding; a Document from `DOMParser` has UTF-8 (*control*) | `elidex-ecs`, VM |
| T3 | `characterSet` and its two aliases after a load by BOM, by header, by `meta`, by default; on an object that is no Document they throw | shell |
| T4 | one page in Shift_JIS, served as bytes: the recorded requests of a style sheet, an image, a frame, a script (*control*), before and after a `<base>` | shell |
| T5 | the same page: a followed link in a tab and in the app mode; a form with `method=post` | shell |
| T6 | the same page, by script: `location.href`, `pushState`, `EventSource`, `Worker`, XHR | shell |
| T7 | *control*: `fetch`, `Request` and `register` on the same page ask with UTF-8 | shell |
| T8 | `a.href`, `a.search` with an absolute URL; a `base` with a query | dom-api |

Mutants: each row of §1.1 set back to the base alone must turn a test red.

## §6. After the landing

The umbrella's §4 table (the row *the encoding of the parse*), §5 (row f) and §6 (gate iii) say that f has landed. Changed in this PR.
