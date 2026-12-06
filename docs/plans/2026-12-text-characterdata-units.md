# Preserve CharacterData code units from script to ECS and back

## §1. Data flow

At 71b725fb the VM string pool accepts raw units through intern_utf16, but TextContent, CommentData, the plugin string payload and the session mutation record's old value carry Rust String. The substring handler and ECS splice helper decode with replacement. Fixing only split_text_at_offset would still corrupt a half when script reads it back or observes a subsequent mutation.

Use one engine-independent DOMString value backed by UTF-16 units at the shared plugin/value boundary. Give it unit length, slice, splice and concatenation, scalar-string input conversion and an explicitly named replacement conversion for scalar-only sinks. Move TextContent, CommentData and each supported CharacterData data payload to that value. Adapt the shared binding string transport and character-data old-value path through observer delivery. Keep attributes and scalar-only protocols on their own declared types. A VM string ID belongs to its VM and must never be stored on the entity.

Inventory direct component accesses and construction, nodeValue/textContent, DOM creation, substring/replacement, clone, normalize, Range text extraction, observer delivery and JS/Wasm adapters with rg for TextContent, CommentData, old_value, encode_utf16 and from_utf16_lossy. Classify each reader as a DOMString consumer or a scalar-only sink. Preserve units at every DOMString boundary and convert explicitly at layout, serialization or a declared scalar ABI boundary according to that consumer's contract. Document the supported Wasm transport and verify shared operations there for representable inputs. A rendering projection cannot be written back into DOM storage. Account for the storage and conversion cost on ASCII text and repeated length reads in review.

The concrete migration starts at these boundaries:

| Boundary at 71b725fb | Change and control |
|---|---|
| VM string pool | Read units with `get` and return via `intern_utf16`. Compare each unit after a JS set/get round trip. |
| ECS TextContent and CommentData | Store the value once on the entity. Construct parser text from valid scalar input and construct script text from arbitrary units. Exercise both producers against one reader. |
| Range node length | Adapt only the two CharacterData payload reads in `crates/dom/elidex-dom-api/src/range/mod.rs` to count units. Set a boundary between surrogate halves to verify the count. The child-list branch belongs to tidx §0.1 row 3. |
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

## §4. Acceptance

At the VM boundary set data to [D800, 0041, DC00], read all units with charCodeAt, clone the node and read again. Remove the middle unit and assert the resulting pair, then put a unit between its halves. Observe the two old values in order and compare units, including a control observer without oldValue. Repeat the slice/splice vectors against engine-independent handlers, including empty, end and invalid offsets. Exercise Comment and CDATA data as well as Text through the applicable engine-independent paths. Run the affected ECS, plugin, session, DOM API and VM tests. Replace a conversion with lossy decoding locally to check the isolated-half assertion distinguishes it. The next PR switches the split operation itself to the shared unit operations.
