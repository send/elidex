# Preserve CharacterData code units from script to ECS and back

## §1. Data flow

At 71b725fb the VM string pool accepts raw units through intern_utf16, but TextContent, CommentData, the plugin string payload and the session mutation record's old value carry Rust String. The substring handler and ECS splice helper decode with replacement. Fixing only split_text_at_offset would still corrupt a half when script reads it back or observes a subsequent mutation.

PM 1630 assigns DOM-Codex the storage remedy for `#11-dom-text-code-unit-fidelity`. Use the [umbrella's storage decision](2026-12-text-characterdata-umbrella.md) throughout PR 1. A single engine-independent DOMString holds either a well-formed String or units containing an isolated surrogate. Its constructors enforce that invariant. Exact slicing may turn scalar text into a units value. Splicing or joining adjacent halves may restore well-formed text; canonicalize it back to String. Equality, length, concatenation and indexing observe UTF-16 units. A single scalar projection returns a borrowed str for the String form and an owned string replacing each isolated surrogate for the units form. Keep no derived cache. A VM string ID belongs to its VM.

Land the producer and consumer migration atomically. At 71b725fb the TextContent census in the umbrella covers elidex-ecs, html-parser, html-parser-strict, script-session, js, dom-api, dom-compat, navigation, css, style, layout-block, render, a11y, form and shell (crate names share the elidex- prefix). Repeat the census at implementation head, including CommentData, string transport and old-value conversions outside those crates. Migrate parser, script, clone, normalize and generated-content producers, and classify accesses as exact DOM reads, scalar projections or component-presence checks. Form and shell can both have script-visible consumers: classify by destination. Rendering and a11y call the type's projection; they never write that projection back. X33 BX-3's generated-content writer currently constructs TextContent in `crates/css/elidex-style/src/generated_content.rs:161`; its input is scalar in either location. PM notifies Layout and L1.

The Wasm host in `crates/script/elidex-wasm-runtime/src/host/funcs.rs` reads validated UTF-8 from guest memory and writes UTF-8 to the packed pointer/length result. Supplementary scalar values are representable, isolated halves are not. Test representable input against the shared operation, invalid input against the existing import error path, and isolate output conversion at the scalar ABI. Returning projected text to that ABI must leave exact DOM storage intact.

After PR 1, attribute values and their script marshalling still belong to the PM 1396 facet of `#11-dom-text-code-unit-fidelity`. That migration reuses this DOMString and verifies a lone-surrogate attribute value and ID round trip. The storage slot stays open. Form-control selection's byte-oriented endpoints remain under `#11-selection-mid-surrogate-fidelity`.

The concrete migration starts at these boundaries:

| Boundary at 71b725fb | Change and control |
|---|---|
| VM string pool | Read units with `get` and return via `intern_utf16`. Compare each unit after a JS set/get round trip. |
| ECS TextContent and CommentData | Store the value once on the entity. Construct parser text from valid scalar input and construct script text from arbitrary units. Exercise both producers against one reader. |
| Range reads of CharacterData | Count units in node_length and replace utf16_offset_to_byte_clamped and each caller in `crates/dom/elidex-dom-api/src/range/mutation.rs` with exact unit operations for stringification and extraction. Cover same-container and partially contained ends. Keep any needed bounds clamp in unit space. The child-list branch belongs to tidx §0.1 row 3. PR 2 exercises live endpoint migration on this exact data. |
| Session and observer records | Follow character-data old values through the session record, observer queue and the VM getter. The no-old-value branch returns null; a requested empty old string remains distinguishable. |

## §2. Coupled invariants

- Storage × script reads. Paired units and either lone half round-trip through data, nodeValue, textContent and substringData.
- Storage × effects. A snapshot of old data remains exact after further writes and after delivery.
- Script reads × effects. After synchronous replacement, data exposes the new sequence while takeRecords exposes the old one when requested.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 | convert strings each way | empty, BMP, paired, isolated | plugin value and VM pool | yes | yes |
| WHATWG DOM §4.10 | substring | offset past end throws, excess count clamps, slice between units | substring handler | yes | yes |
| WHATWG DOM §4.10 | replace data | insert, delete, replace, count beyond remainder, offset beyond end | ECS splice and shared operation | yes | yes |
| WHATWG DOM §4.3.3 | oldValue | requested or absent, record survives later writes | observer record conversion | yes | yes |
| WHATWG DOM §5.6 | Range stringifier and extract | both ends in one Text or one partially contained end, including a half pair | Range text slicing | yes | yes |

## §4. Acceptance

Use [0041, D83D, DE00, 0042] to distinguish exact offsets from either end of the string. Range [1,2) returns D83D, [2,3) returns DE00; extracting the latter leaves [0041, D83D, 0042]. Repeat across sibling boundaries. Assert both canonical storage transitions and the projected scalar output: splitting the pair produces a lone unit that renders as FFFD but reads back unchanged; rejoining the halves returns the original scalar, with a borrowed projection on repeated reads. Keep an ASCII generated-content layout control through BX-3's active producer and an accessible-name control through the shared projection.

At the VM boundary set data to [D800, 0041, DC00], read all units with charCodeAt, clone the node and read again. Remove the middle unit and assert the resulting pair, then put a unit between its halves. Observe the two old values in order and compare units, including a control observer without oldValue. Repeat the slice/splice vectors against engine-independent handlers, including empty, end and invalid offsets. Exercise Comment and CDATA data as well as Text through the applicable engine-independent paths. Run the affected ECS, plugin, session, DOM API and VM tests. Replace a conversion with lossy decoding locally to check the isolated-half assertion distinguishes it. In this migration, the existing split producer also obtains head and tail from exact unit slices; verify both stored payloads in the DOM API test. PR 2 owns the public split binding, exceptions, ordered session effects and the end-to-end endpoint controls.
