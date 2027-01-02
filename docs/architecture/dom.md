# Architecture: DOM (html-parser, dom-api, a11y)

## elidex-html-parser

- **Document parsing**: `parse_html(&str)` (UTF-8, tolerant html5ever = §11.3 Tier-2), `parse_progressive(&[u8], charset_hint)` (byte input with charset auto-detection + design doc §11.3 strict-first dispatch: tries `parse_strict` for conforming HTML5, falls back to the tolerant html5ever backend on the first §13.2.2 parse error over the same decoded text), `parse_strict(&str)` (strict mode = §11.3 Tier-1, rejects documents with parse errors).
- Decoded documents enter through `parse_progressive_str` or `parse_progressive_dom`. Both tiers borrow scalar input. For isolated UTF-16 units the strict tokenizer reports the original code-unit offset before newline folding. Recovery escapes these units and literal U+0080, then decodes completed RcDom fields. Text, Comment, attribute local names and attribute values keep exact UTF-16 units. The parser decodes each surviving name and value separately after token duplicate handling and foreign adjustment. Element tags and doctype fields retain scalar projection. The creation-time `is` value survives content edits and cloning. Only scalar candidates can match registry keys. See [attribute recovery and creation state](../plans/2026-12-attribute-code-units-parser.md). See [the transport and collision proof](../plans/2026-12-text-characterdata-markup.md#2-recovery-transport-pm-1772).
- `parse_fragment_progressive_checked` retries only markup errors after strict teardown. It fires `MutationEvent::SubtreeCreated` with the cause `FragmentParse` once per returned root, before the caller places the root; inside an open `DispatcherTake` window the event waits for the close of that window. Both tiers use the current context name, namespace, attributes, inclusive form ancestor and scripting flag. Already-decoded FEFF is data. Direct and queued script markup share this fragment path, including inert DOMParser with scripting disabled. Full document parsing for DOMParser remains under `#11-domparser-full-document-parse-fidelity`.
- **Charset detection** (`charset.rs`, HTML §13.2.3.2) checks and removes a BOM first, then considers the HTTP charset hint. Without either, it checks the first 1024 bytes for a UTF-16 XML prefix, then scans for a complete meta declaration in document order, skipping comments. If none qualifies, it checks the XML declaration in the same bytes. The fallback is UTF-8.
- **ParseResult**: `encoding: Option<&'static str>` (detected encoding, set by `parse_progressive`; `None` for the bare-`&str` entry points `parse_html`/`parse_strict`) and `tier: ParseTier` (`Clean` = strict/Tier-1 produced the tree, `Recovered` = tolerant/Tier-2 backend — intrinsic to the producing backend, making the §11.3 strict-vs-fallback gradient observable).
- **Script elements**: both tiers mark each script element with `ScriptState` (`elidex-ecs`) and list those that reached their own end tag in `ParseResult::scripts`, in the order of those tags (`recover.rs` watches html5ever for it). Scripts of an ordinary fragment count as started and never run.
- **StrictParseError**: `Display` + `Error` impl, carries `Vec<String>` of WHATWG HTML §13.2.2 parse-error *names* (e.g. `"missing-attribute-value"`) — strict aborts on the first parse error, so typically a single name. Owned by `elidex-html-parser-strict` and re-exported.
- **Dependencies**: `encoding_rs 0.8` for charset detection/transcoding.

## elidex-dom-api

- **Engine-independent DOM API handlers**: Concrete implementations of `DomApiHandler`/`CssomApiHandler` traits from `elidex-script-session`. No dependency on boa or any JS engine.
- **document.rs**: `QuerySelector` (CSS selector matching via `elidex_css::Selector::matches()`), `GetElementById`, `CreateElement`, `CreateTextNode`, `query_selector_all()` standalone function.
- **element.rs**: `AppendChild`, `InsertBefore`, `RemoveChild` (direct `EcsDom` operations), `Get/Set/RemoveAttribute`, `Get/SetTextContent`, `GetInnerHtml` (HTML serialization with escaping).
- **class_list.rs**: `ClassListAdd/Remove/Toggle/Contains` — operates on `Attributes` class string.
- **style.rs**: `StyleSetProperty/GetPropertyValue/RemoveProperty` — `InlineStyle` component operations. Auto-inserts `InlineStyle` if missing.
- **computed_style.rs**: `GetComputedStyle` (CssomApiHandler) — delegates to `elidex_style::get_computed_as_css_value()`.
- **util.rs**: `require_string_arg()`, `require_object_ref_arg()`, `escape_html()`, `escape_attr()`.

## elidex-script-element

- `prepare()` is HTML §4.12.1.1 *prepare the script element*: whether a script runs, from what source, and when. It writes `ScriptState` and neither fetches nor runs anything. The loader (`elidex-navigation`) prepares the parser's scripts; `elidex-form` prepares those of a `DOMParser` document, none of which run.

## elidex-html-interaction

- What an HTML element does when it is activated, over the `ActivationHost` of `elidex-script-session`: `activate_button()` (HTML §4.10.6) and `submit_form()` (§4.10.22.3, up to the request on the Document entity that the shell performs).

## elidex-a11y

- **build_tree_update()**: Walks ECS DOM pre-order → AccessKit `TreeUpdate`. `TREE_ROOT_ID = 0` sentinel for document root (safe because hecs entities are `NonZeroU64`). Skips `aria-hidden="true"` elements.
- **Role mapping**: `tag_to_role()` maps ~30 HTML tags, `aria_role_from_str()` maps ~60 ARIA role strings. Special cases: `img` with empty `alt` → GenericContainer, `a` without `href` → GenericContainer.
- **ACCNAME algorithm**: `compute_accessible_name()` — priority: `aria-labelledby` (id reference resolution) → `aria-label` → `alt` (img) → text content → `title`.
- **entity_to_node_id()**: `Entity.to_bits().get()` → `NodeId(u64)`.
- **Dependencies**: elidex-ecs, elidex-plugin (LayoutBox), accesskit 0.24.
