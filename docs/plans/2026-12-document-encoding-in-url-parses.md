# The document's encoding in *encoding-parse a URL*

PR **f** of `docs/plans/2026-12-document-base-url-umbrella.md` (§5). Its two open decisions are the home of the encoding and which readers *encoding-parse* and which only *parse*. This plan takes both.

What a page gets: on a page in Shift_JIS, EUC-JP, windows-1252 or another legacy encoding, a link, form action, image, frame or script-made request whose query holds non-ASCII characters asks for the URL that the page's author wrote for that encoding. `document.characterSet` names the encoding the page was decoded with.

## §0. The change

1. The encoding of a Document (DOM §4.5) is one component on the Document, `DocumentEncoding` (NEW), in `elidex-ecs`. It holds the encoding itself. A Document without it has UTF-8, the default of DOM §4.5.
2. The query rule of the URL parser (URL §4.4, query state, with URL §1.3 *percent-encode after encoding*) is one method, `UrlEnvironment::parse` (NEW), and every reader of §1.1 goes through it. The external classic scripts have this rule for themselves today (`encode_query` in `crates/dom/elidex-script-element/src/external.rs`); it moves, and they call the method.
3. A reader that *encoding-parses* takes one value, `UrlEnvironment` (NEW): the base URL and the encoding, read at the same step. Its method gives the result as a type of its own, `EncodingParsedUrl` (NEW), which nothing else can make. A reader that only *parses* takes the base URL and gives a `Url`, as before.
4. The old inputs go in the same PR (§4.1), so that no reader keeps a second way to a base or an encoding.

Not taken:

- **The encoding as a second argument beside the base.** Then a caller can give one and forget the other, and a snapshot can hold two values of two times.
- **The label as a string.** Each reader would look the encoding up again, and a label that names no encoding would be a state to handle.
- **`ScriptEncoding` used as the document's encoding.** It is *the encoding a classic script falls back to* (HTML §4.12.1.1, step 25), which the `charset` attribute can replace. It keeps that meaning, and reads the document's encoding where there is no such attribute. It is no component any more.

## §1. The readers

The population is every production call of the function that gives the API base URL, of the loader's `ParserBases`, of `document_base_url` in a parse, and the freeze of a `base`. The commands at the head of the implementation: C1 to C5 of the umbrella's §1, and

`git grep -nP '^(?!\s*//).*(api_base_url|for_element|parse_with_base|compute_frozen_url)\(' -- crates/shell crates/script/elidex-js/src crates/dom/elidex-dom-api/src ':!*tests*'`

(control: `resolve_url_or_syntax_error` in `crates/script/elidex-js/src/vm/host/location.rs`).

### §1.1 Encoding-parse: they take the environment

| Reader | File | Spec |
|---|---|---|
| `Location`: `href`, `assign`, `replace` | `crates/script/elidex-js/src/vm/host/location.rs` | HTML §7.2.4 |
| `window.open` | the same `resolve_url_or_syntax_error` | HTML §7.2.2.1 |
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

A URL that the loader writes into a log (`display_parsed`) is parsed the same way as the fetch that it reports.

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
| requests taken from the VM (`resolve_nav_url`) | no reader: it parses the serialization of a URL that is resolved already, which is ASCII, so no encoding can change it |

### §1.3 Outside this PR

- The encoding of a **form's entries** (HTML §4.10.22.5, *selecting a form submission encoding*, `accept-charset`, the `_charset_` entry): `#11-form-entry-hidden-charset`. It reads the component that this PR adds.
- The `[ReflectURL]` getters (`img.src` and others): `#11-url-reflecting-attribute-getters-unresolved`, after c2. They take the same environment.
- HTML §13.2.3.2, step 6, the encoding of a same-origin container document as a guess for a framed document: the decoder has no such input. It changes what is decoded, not how a URL is parsed. `#11-frame-document-ignores-parent-encoding`.
- HTML §13.2.3.4, *change the encoding*, for a `meta` element after the first 1024 bytes: the decoder decides once, before the parse. The component names the encoding that the decoder used, in this case too.
- `a.href` of an empty `href` attribute gives the empty string: the value of the base there is c2's.

## §2. Coupled invariants

| | Invariant |
|---|---|
| I1 | One home: the encoding of a Document is `DocumentEncoding` on it, or UTF-8 without it |
| I2 | One writer per Document: the loader, with the encoding the decoder used, before anything of the document is parsed as a URL; and the clone of a Document |
| I3 | The kind of the parse is seen in the type: the code behind a reader of §1.1 takes an `EncodingParsedUrl`, or a `UrlEnvironment` with the string; the code behind a reader of §1.2 takes a `Url` |
| I4 | Base and encoding are read at the same step, the one the spec gives to the reader |
| I5 | The rule of the query is in one method, and the encoder runs once over the whole query |
| I6 | A stored reference is resolved with the environment that it was first resolved with |

| Pair | Meeting point |
|---|---|
| I1 × I2 | the component is written in `publish_document` before `finish_parsed_document`, because the freeze of the first `base` reads it. A document made from a string (`srcdoc`, `about:blank`, `DOMParser`, a template's document) gets no component |
| I1 × clone | DOM §4.4, *clone a single node*, Document step 1, copies the encoding. `crates/core/elidex-ecs/src/dom/tree_clone.rs` copies the component beside `AboutBaseUrl` and lists it in the table at its head |
| I2 × I4 | the loader decides the encoding once, before the parse (§1.3 names the step of HTML that would change it later), and nothing writes it after that, so a snapshot of it is right at every later step. The snapshot is for the base; the pair is one value so that no reader has to know this |
| I3 × worker | the VM's environment is the Document's in a Window with a bound Document, else the present base with UTF-8. The answer is made in one place (`crates/script/elidex-js/src/vm/host/navigation.rs`), so a worker reader and a Window reader that share code need no branch |
| I3 × `ParserBases` | an element that was created before the first `base` takes the fallback base, but the same encoding: `ParserBases` holds the encoding once and gives an environment per element |
| I4 × frame | *process the iframe attributes* parses `src` in the creator. The creator's base also travels on as the about base URL of the new document; the encoding does not, since the new document has its own |
| I3 × worker script | `resolve_worker_script_url` checks a URL and does not parse one, and its crate has no dependency on `elidex-ecs`. It takes the parsed URL. One function in the VM does what comes before the check, in this order: it refuses an empty string with a `TypeError`, as now (a rule of the constructor here, not of HTML §10.2.6.3), parses in the environment, turns a failure into a `SyntaxError`, and takes the `Url` out of the `EncodingParsedUrl`. After the parse the empty string could not be told from the URL of the base. T6 holds what the type cannot hold across the crates |
| I3, I4 × XHR | `Machine::open` calls the parse at step 5 of XHR §3.5.1, after it has checked the method, and its crate has no dependency on `elidex-ecs`. It keeps its closure, which gives a `Url`. The VM reads the environment before the call, since no script runs between the two, and the closure parses in it and takes the `Url` out. So the errors keep their order, and the type ends at the VM here too |
| I6 × loader | the scripts of the parse are resolved by `ScriptOptions::resolve` alone, with the environment of their preparation: by the loader, by `prepare_inline_scripts`, which has no network, and for the line in the log. An `async` one that is sent after the publication keeps the parsed URL (`ParserAsync`). The closure that fetches gets the reference and the options, and no base |
| I3 × script | the *encoding a classic script falls back to* is not the encoding of the parse: `<script charset=utf-8 src="/s?あ">` in a Shift_JIS document asks with Shift_JIS and decodes the answer as UTF-8. `ScriptOptions` holds both: `encoding`, and the environment of its preparation |
| I6 × images | an entry of the image table holds the written reference and shares a long base with others. It holds the shared environment in place of the base, so the first request, the search for the same request, the search among the failed ones and the retry resolve in the same way. All entries of a document have one encoding, so the hash of the resolved URL stays the key, and no comparison is added |
| I5 × tab and newline | URL §4.4, *basic URL parser*, step 3, removes every ASCII tab and newline before the state machine runs. The `url` crate skips them inside the query instead and gives the encoder one part at a time; ISO-2022-JP has a state, so each part would end with its own escape sequence. The method removes them first when the output encoding is not UTF-8. The result is that of step 3 |
| I5 × UTF-8 | for UTF-8, and for UTF-16 and *replacement*, whose output encoding is UTF-8 (Encoding §4.3), the method gives no override to the parser, so the usual case does what it does now |
| I5 × scheme | the URL parser itself applies the encoding only to a special URL that is not `ws` or `wss`. The method does not test the scheme |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.4.2 Parsing URLs | encoding-parse a URL 1 | default UTF-8 | `UrlEnvironment` (NEW) | ✓ | yes |
| WHATWG HTML §2.4.2 Parsing URLs | 2 | a Document | dom-api readers, loader, shell | ✓ | yes |
| WHATWG HTML §2.4.2 Parsing URLs | 3 | a settings object of a Window; of a worker | `VmInner::url_environment` (NEW) | ✓ | yes |
| WHATWG HTML §2.4.2 Parsing URLs | 4, 5 | the base; the parser | base as it is; `UrlEnvironment::parse` (NEW) | ✓ | yes |
| WHATWG HTML §4.2.3 The base element | set the frozen base URL 2; `href` getter 3 | — | `compute_frozen_url`, `href_environment` | ✓ | yes |
| WHATWG HTML §13.2.3.2 Determining the character encoding | result | BOM, transport, prescan, default | read only: `ParseResult::encoding` | ✓ | yes |
| WHATWG DOM §4.5 Interface Document | encoding; `characterSet`, `charset`, `inputEncoding` | name of the encoding | `GetCharacterSet` | ✓ | no |
| WHATWG DOM §4.4 Interface Node | clone a single node, Document 1 | encoding | `tree_clone.rs` | the encoding only | no |
| WHATWG URL §4.4 URL parsing | basic URL parser 3 | tab and newline | the method | ✓ | yes |
| WHATWG HTML §4.8.4.3.5 Updating the image data | 14 | the first request; the same one again | `images.rs`, `image_requests.rs` | ✓ | yes |
| WHATWG URL §4.4 URL parsing | query state 1, 2 | UTF-8; non-special, `ws`, `wss`; other | the parser; the method | ✓ | yes |
| WHATWG URL §1.3 Percent-encoded bytes | percent-encode after encoding 7 | encodable; not encodable (`%26%23…%3B`) | the method | ✓ | yes |

**Breadth**: K=3, M=12. One PR.

### §3.1 User-input touch audit

The query of every URL of a reader in §1.1 flows through the method; those of §1.2 stay with the URL parser and UTF-8. The bytes come from `encoding_rs`; the parser percent-encodes them. No byte reaches a host, a path or a fragment through the override, and the origin of the result is the same as with UTF-8. The checks on the result (scheme, origin, CSP) run on the parsed URL, as now.

## §4. The code

- `crates/core/elidex-ecs`: `DocumentEncoding` with `from_label` and `name`; `EcsDom::document_encoding(document)` (NEW), which gives UTF-8 without a component; `UrlEnvironment { base: Url, encoding }` with `parse`; `EncodingParsedUrl` with a private field and an accessor that gives the `Url`. The crate gets the workspace's `encoding_rs`, which is in the lock file already; it has `url`. They are here because the clone of a node and the image table, both in this crate, use them. The entries of `images.rs` hold an `Arc<UrlEnvironment>`; `bind_parsed_image` takes it, and only a new entry copies the reference.
- `crates/dom/elidex-dom-api`: `url_environment(dom, document, document_url)` (NEW), built on `api_base_url`; `ParserBases::for_element` gives a shared environment. `GetCharacterSet` gives the name of the document's encoding. `characterSet` has a handler there, but the VM binds none of the three names of DOM §4.5: `characterSet`, `charset` and `inputEncoding` are bound to it, beside `compatMode` in `crates/script/elidex-js/src/vm/host/document.rs`.
- `crates/dom/elidex-script-element`: `ScriptOptions` takes the environment when the element is prepared; `resolve` takes the reference alone. A script that waits for its response keeps the `ScriptEncoding` and not the environment, so that a long base URL is not kept once for each element. `ScriptEncoding` is a plain value.
- `crates/api/elidex-api-workers`: `resolve_worker_script_url` takes the parsed URL. Its checks of the scheme and the origin do not change; the errors for an empty string and for a failed parse move to the VM with the parse.
- `crates/api/elidex-api-xhr`: no change.
- `crates/script/elidex-js`: `VmInner::url_environment` beside `api_base_url`. Every reader of §1.1 in the VM goes through one function on it, which parses and gives the `EncodingParsedUrl`. The VM only marshals.
- `crates/shell/elidex-navigation`, `crates/shell/elidex-shell`: the lines of §1.1. `PipelineResult` gets the environment beside `api_base_url`; `parse_nav_url` takes it.

### §4.1 What goes

- The field `document_encoding` of `ScriptOptions`, the argument `base` of its `resolve`, and `base_url` of the trait `ScriptHost`.
- `encode_query` in `crates/dom/elidex-script-element/src/external.rs`, and `ScriptEncoding` as a component with `set_document`.
- The absolute parse before the join in `parse_with_base` of `crates/dom/elidex-dom-api/src/element/href_accessor.rs`: an absolute URL has a query too.
- The argument `base` of the closure of `resolve_scripts`, of `resolve_and_fetch_text` for a script, and the `base.join` of `prepare_inline_scripts`, all in `crates/shell/elidex-navigation/src/loader.rs`.
- `base.join` in `crates/core/elidex-ecs/src/images.rs` and in the retry of `crates/shell/elidex-navigation/src/image_requests.rs`.
- The base alone as the argument of `parse_nav_url`, and each call of `api_base_url` in a reader of §1.1.

### §4.2 Size

| Part | Lines, with tests |
|---|---|
| the types, the component, the clone | 250 |
| the image table and its retry | 150 (most of it in the calls of its tests) |
| the classic scripts and the loader | 200 |
| dom-api: environment, `base`, `a` and `area`, `characterSet` | 200 |
| the VM: six constructors and methods, three getters | 250 |
| the shell: links, forms, frames | 200 |
| the tests with bytes of T3 to T7 | 450 |

About 1,700 lines in seven crates. It stays one PR: the types make the old inputs impossible only when all readers have moved.

No hot path is touched: `layout_reader.rs`, `screen.rs` and the frame loop read the base URL alone, as now.

## §5. Tests

Each is red on the parent commit unless it says *control*.

| | Case | Where |
|---|---|---|
| T1 | `UrlEnvironment::parse`: Shift_JIS, windows-1252 with a character it lacks, ISO-2022-JP over several characters, UTF-16 as UTF-8; path and fragment stay UTF-8; `ws:` stays UTF-8. In ISO-2022-JP `/?あ`, a tab and `い` give the same as `/?あい`; so do a newline and a tab in the path; in UTF-8 too (*control*) | `elidex-ecs` |
| T2 | a clone of a Document keeps the encoding; a Document from `DOMParser` has UTF-8 (*control*) | `elidex-ecs`, VM |
| T3 | the value of `characterSet` and its two aliases after a load by BOM, by header, by `meta`, by default, and by two `meta` elements, Shift_JIS within the first 1024 bytes and EUC-JP after them (Shift_JIS, the encoding of the decoder). The parent has no such attribute, so the control is a change of the handler back to its constant: each case but the default must fail | shell |
| T4 | one page, served as bytes in Shift_JIS (`あ` in a query is `%82%A0`) and in EUC-JP (`%A4%A2`; UTF-8 has `%E3%81%82`): the recorded requests of a style sheet, an image and a script (*control*), before and after a `<base>`, and of a frame after it. The manifest link makes no request, and only the first one counts: two pages, with the link before and after the `<base>`, and the value of `manifest_url` | shell |
| T5 | the same page: a followed link in a tab and in the app mode; a form with `method=post` | shell |
| T6 | the same page, by script: `location.href`, `pushState`, `window.open`, `EventSource`, `Worker`, XHR, and a script element that a script inserts. *Controls*: `new Worker('')` throws a `TypeError`, a URL that does not parse a `SyntaxError`; `open` with a bad method and a bad URL reports the method | shell |
| T7 | *control*: `fetch`, `Request` and `register` on the same page ask with UTF-8 | shell |
| T8 | `a.href`, `a.search` with an absolute URL; a `base` with a query | dom-api |
| T9 | a link of a Shift_JIS document that is adopted by a document in UTF-8 gives `%E3%81%82`; the same link in a clone of its first document gives `%82%A0` | dom-api |
| T10 | in Shift_JIS, the image `/p?あ` twice: one request, with `%82%A0`; the same reference again after a failure finds the failed one and makes no request; an image that waited while another request was refused is asked for again with the same URL. Three tests, so that each of the three places can fail alone | `elidex-ecs`, `elidex-navigation` |
| T11 | `<script charset=utf-8 src="/s?あ">` in a Shift_JIS document: the query has `%82%A0`, the body is decoded as UTF-8 (*control*: the classic scripts have the rule on the parent) | shell |

Mutants: each row of §1.1 set back to the base alone must turn a test red.

## §6. After the landing

The umbrella's §4 table (the row *the encoding of the parse*), §5 (row f) and §6 (gate iii) say that f has landed. Changed in this PR.
