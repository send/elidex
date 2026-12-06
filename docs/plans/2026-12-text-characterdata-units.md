# Preserve CharacterData code units from script to ECS and back

## §1. Data flow

At 71b725fb the VM string pool accepts raw units through intern_utf16, but TextContent, CommentData, the plugin string payload and the session mutation record's old value carry Rust String. The substring handler and ECS splice helper decode with replacement. Fixing only split_text_at_offset would still corrupt a half when script reads it back or observes a subsequent mutation.

PM 1630 assigns DOM-Codex the storage remedy for `#11-dom-text-code-unit-fidelity`. Implement the [umbrella's storage decision](2026-12-text-characterdata-umbrella.md) in elidex-plugin, which already supplies types to ECS. Change the payload of the existing String variant in `crates/core/elidex-plugin/src/js_value.rs` to the opaque DOMString. ECS components and observer records use this same value. Public operations provide scalar and arbitrary-unit construction, unit length, equality, indexing, slicing, splice, concatenation, exact unit iteration and one scalar projection. Callers consume the projection as text. Only the defining module can inspect the two forms or test their canonicalization and projection ownership. Well-formed input uses String; an isolated surrogate requires units. A join that restores well-formed text restores String storage. The projection borrows scalar text or replaces isolated units on demand without caching. VM string IDs stay in the VM.

Land the producer and consumer migration atomically. At 71b725fb the TextContent census in the umbrella covers elidex-ecs, html-parser, html-parser-strict, script-session, js, dom-api, dom-compat, navigation, css, style, layout-block, render, a11y, form and shell (crate names share the elidex- prefix). Repeat the census at implementation head, including CommentData, string transport and old-value conversions outside those crates. Migrate parser, script, clone, normalize and generated-content producers, and classify accesses as exact DOM reads, scalar projections or component-presence checks. The public consumers and scalar sinks below determine the output at each boundary. Shell's direct TextContent reference in this census is a test. Rendering and a11y call the type's projection; they never write that projection back. X33 BX-3's generated-content writer currently constructs TextContent in `crates/css/elidex-style/src/generated_content.rs:161`; its input is scalar in either location. PM briefs Layout when it resumes.

The Wasm host in `crates/script/elidex-wasm-runtime/src/host/funcs.rs` reads validated UTF-8 from guest memory and writes UTF-8 to the packed pointer/length result. Supplementary scalar values are representable, isolated halves are not. Test representable input against the shared operation, invalid input against the existing import error path, and isolate output conversion at the scalar ABI. Returning projected text to that ABI must leave exact DOM storage intact.

During the transition CharacterData uses DOMString while attribute storage and its marshalling still carry Rust String. DOM-Codex owns the unscheduled PM 1396 attribute facet of `#11-dom-text-code-unit-fidelity`; 2026-12-31 is its ledger re-evaluation date. That migration reuses DOMString and owns the lone-unit attribute and ID round trip. Form-control selection's byte-oriented endpoints remain under `#11-selection-mid-surrogate-fidelity`.

The concrete migration starts at these boundaries:

| Boundary at 71b725fb | Change and control |
|---|---|
| VM ↔ shared operation | Preserve IDL conversion and its exceptions in the VM. After conversion, dom_bridge reads exact units from the pool once and returns shared string results via intern_utf16. Replace the lossy CharacterData splice and substring helpers. |
| HTML parser → ECS | Decoded network input supplies scalars. Script-supplied markup can contain any units. dom_inner_html.rs (including setters using the shared fragment path) and the HTML branch of dom_parser.rs currently call get_utf8 before parsing. Carry exact units through input preprocessing, tokenization, strict-first and reachable tolerant fallback to emitted Text and Comment payloads. Preserve the parse error for a surrogate and its unit in the token. A VM-only marshalling change cannot repair a parser that already received FFFD. |
| Descendant text, serialization and forms | Accumulate exact units in descendant textContent and normalize. In element/markup.rs serialize Text (escaped or raw according to context) and Comment through a DOMString accumulator. Return exact units through every VM getter using this serializer. In the option value fallback retain the specified text processing on exact descendant text, return the value via html_select_proto.rs and compare the setter's converted units against option values. An explicit value attribute uses the existing attribute carrier during PM 1396. |
| Rendering and accessibility | Ordinary inline collection, intrinsic measurement, rendering and accessible-name computation consume the shared scalar projection. Preserve the source on the node and retain the generated-content ASCII control. |
| Range and Selection | Count CharacterData length in units. In range/mutation.rs replace all eight calls of utf16_offset_to_byte_clamped (four stringifier, four extract; the import is separate) with unit operations. Include fully contained Text in the exact accumulator. Carry output through range_proto.rs native_range_to_string and selection.rs to dom_selection_proto.rs. Keep current Range-backed Selection behavior under `#11-selection-stringifier-rendered-text`. Extraction handles the existing Text subset; kind-preserving Comment/CDATA extraction goes to `#11-range-comment-extract-clone` and nested partial ancestor extraction to `#11-range-extract-partial-ancestor-clone`. L3 tidx §0.1 rows 3–4 own child counts and spans. PR 2 owns split-specific live migration. |
| Session and observer records | Carry Option<DOMString> through session mutation records, observer-specific old-value selection, the queue in elidex-api-observers and materialization in vm/host/mutation_observer.rs. Both takeRecords and callback delivery use the same stored snapshot. |

## §2. Coupled invariants

- Storage × script reads. Paired units and either lone half round-trip through data, nodeValue, textContent and substringData.
- Storage × effects. A snapshot of old data remains exact after further writes and after delivery.
- Script reads × effects. After synchronous replacement, data exposes the new sequence while takeRecords exposes the old one when requested.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 | convert JS input | annotated null becomes empty; otherwise ToString may return units or throw before mutation | VM entry and dom_bridge | yes | yes |
| Web IDL §3.2.10 | return DOMString | empty, scalar, pair, isolated unit | shared value → VM pool | yes | yes |
| Infra §4.7 | length, equality and scalar conversion | count/compare units; pairs decode together and each unpaired unit projects to FFFD | DOMString and scalar sinks | yes | yes |
| WHATWG HTML §13.2.3.5 | preprocess parser input | decoded scalar stream or script string with a surrogate parse error | fragment and document parsers | yes | yes |
| WHATWG HTML §13.3 | serialize descendants | raw/escaped Text or delimited Comment | markup accumulator and VM getters | yes | yes |
| WHATWG HTML §4.10.10 | option value | explicit attribute or text-derived fallback | form option value | yes | yes |
| WHATWG HTML §4.10.7 | select value | read selected value or empty; compare setter input and select first match or none | shared form operation and VM | yes | yes |
| WHATWG DOM §4.4 | descendant text and normalize steps 1–4 | empty, adjacent nonexclusive boundary, contiguous exclusive Text units | textContent and normalize | yes | yes |
| WHATWG DOM §4.11 | split steps 4–5, 8 | form tail, create Text and replace original tail, including between paired units | existing split payload producer | payload only; PR 2 covers live effects | yes |
| WHATWG DOM §4.10 | substring | offset past end throws, excess count clamps, slice between units | substring handler | yes | yes |
| WHATWG DOM §4.10 | replace data | insert, delete, replace, count beyond remainder, offset beyond end | ECS splice and shared operation | yes | yes |
| WHATWG DOM §4.3.2 | queue per interested observer | requested old value (including empty) or null; drain synchronously or at notification | observer selection and queue | yes | yes |
| WHATWG DOM §4.3.3 | read oldValue | null, empty, arbitrary saved units | VM record creation | yes | yes |
| WHATWG DOM §5.6 | stringifier and extract | same-container ends, fully contained Text, partial start/end, collapsed | Range unit slice and two VM returns | supported Text paths; extraction gaps in §1 | yes |

Preflight reports 14 rows across four specifications and recommends considering a split. The public parser, ECS data, observer snapshots and script-facing accumulators share the same payload: landing a scalar adapter between them could pass length tests while changing the units. Retain the atomic migration and submit this scope to PM for the delta review. Preflight has no Infra label mapping; `.claude/tools/webref heading infra 4.7` verifies Strings and `.claude/tools/webref body infra scalar-value-string` verifies the projection rule.

## §4. Acceptance

Through JS, read both Range.toString and the existing Range-backed Selection string. In [0041, D83D, DE00, 0042], Range [1,2) returns D83D and [2,3) returns DE00. Extract [2,3) and inspect the fragment and residual [0041, D83D, 0042]. Repeat across siblings with partial ends and a fully contained Text. For ordinary replaceData in a six-unit node, replace at offset 1 with count 3 and two inserted units: an endpoint at 2 moves to 1 and an endpoint at 5 moves to 4. Repeat with count beyond the remainder, checking the removal clamps to available units. Existing live bridge owns the writes.

Feed isolated high and low units through innerHTML and DOMParser(text/html) in both Text and Comment contexts. Read node data with charCodeAt; exercise both parser backends where reachable and keep decoded supplementary-scalar input as a control. Serialize escaped markup characters beside an isolated unit and a Comment, and compare the returned units. Concatenate adjacent high/low Texts with element.textContent and normalize; verify the surviving node's units. Use two attribute-less options with D800 and FFFD: set select.value to each, then check selectedIndex and the getter to distinguish the options.

Start with empty data. Write D800 then a different value before delivery. Inspect per-observer queue entries and final records: requested oldValue yields empty then D800; unrequested yields null twice. Run independently via takeRecords and via callback delivery, retain a delivered record across another write and reread it. Run inline layout and accessible-name computation on isolated data, check their scalar output and reread that node's original units from JS. Test the ASCII generated-content producer. Check private storage transitions and borrowing only inside elidex-plugin.

Keep this producer migration atomic. If script markup cannot land with the full migration, send PM a revised slicing proposal before implementation: move the entire script-markup producer from VM input through both reachable parsers, ECS outputs and public tests together. Every additional slice must likewise own an entire producer.

At the VM boundary set data to [D800, 0041, DC00], read all units with charCodeAt, clone the node and read again. Remove the middle unit and assert the resulting pair, then put a unit between its halves. Observe the two old values in order and compare units, including a control observer without oldValue. Repeat the slice/splice vectors against engine-independent handlers, including empty, end and invalid offsets. Exercise Comment and CDATA data as well as Text through the applicable engine-independent paths. Run the affected ECS, plugin, session, DOM API and VM tests. Replace a conversion with lossy decoding locally to check the isolated-half assertion distinguishes it. In this migration, the existing split producer also obtains head and tail from exact unit slices; verify both stored payloads in the DOM API test. PR 2 owns the public split binding, exceptions, ordered session effects and the end-to-end endpoint controls.
