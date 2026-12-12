# K — exact attribute keys and live identity

Part of the [attribute program](2026-12-attribute-code-units-umbrella.md), after V. This coordinate changes the stored key and every producer or observer of a DOM attribute name. The parser continues to supply projected scalar keys until P. Use a direct setAttribute call to reproduce the failure independently of parsing.

## §1. Key domain and operations

[DOM §1.4](https://dom.spec.whatwg.org/#valid-attribute-local-name) excludes the empty name, ASCII whitespace, NUL, slash, equals and greater-than. An isolated surrogate passes that predicate. A name with an isolated unit and a name with a genuine replacement character can therefore coexist. [DOM §4.9](https://dom.spec.whatwg.org/#dom-element-setattribute) validates before the HTML lowercase step, then searches by qualified name. A lookup does not run the setter's validity check. Preserve Web IDL conversion order before the operation. Apply the existing document-kind assumption only to the supported HTML document model.

1. Change `Attributes` to `IndexMap<DomString, DomString>`. Reuse the canonical storage invariant in `elidex-plugin/src/dom_string.rs`. Equality and hash must agree for a pair created via units or UTF-8. A borrowed scalar key must never equal a projected isolated unit. Use an exact borrowed lookup for ASCII constants. Define a borrowed scalar query in elidex-ecs implementing `indexmap::Equivalent<DomString>` using `as_scalar` for equality. Give the query the same hash as its borrowed str. Implement the corresponding hash in elidex-plugin for DomString. Hash scalar variants as the scalar string, unpaired variants by tagged units. Test hash agreement and lookup before switching callers. Never implement a total Borrow<str> for unpaired data. Keep one ordered map and one lookup algorithm. Overwrite keeps position, removal shifts later entries and re-add appends.
2. Move `AttrData.local_name`, `AttrEntityCache.entries`, constructor input and `resolve_attribute_qname` to the exact key domain. Use unit-wise validation and ASCII-only folding of A–Z on HTML elements in HTML documents. Keep foreign case. Preserve createAttribute's document rule and verbatim attached Attr operations. Never lowercase a carried Attr name a second time. Use the same resolved key for cache lookup, mutation, version decisions and wrapper invalidation. Check reserved ASCII dispatch via exact matches. A non-ASCII name can have an ASCII prefix, so prefix-based dataset checks cannot reject the whole name.
3. Carry keys in `Mutation::SetAttribute`, `Mutation::RemoveAttribute`, `MutationRecord.attribute_name`, `attribute_record`, `MutationEvent::AttributeChange` and its consumers. Change `attribute_filter` and record name in elidex-api-observers, JS `parse_attribute_filter` and record creation. Store exact observed names in both registry order and membership structures, upgrade and reaction payloads. Existing event-handler, form and style hooks match recognized names only. Keep existing version updates, scheduling and lifetime ownership.
4. Use `require_dom_string_arg` in name-taking handlers including `element/{props,attrs}.rs` and `char_data/attr.rs`. Replace `get_utf8` and scalar interning in VM `element_attrs.rs`, `attr_proto.rs`, `named_node_map.rs`, createAttribute and dataset argument and result paths. Preserve exact VM IDs through live retrieval, detached snapshots, replacement and invalidation. Convert VM units before any conflicting ECS borrow. Reuse engine-independent resolution, validation and mutation. No VM-side duplicate matching algorithm.
5. Enumerate stored names in insertion order through getAttributeNames and NamedNodeMap item, iterator and supported named access. For existing NUL-delimited name lists join and split on unit zero without a scalar intermediary. Valid attribute names cannot contain zero. Check the empty-list and dataset empty-key cases separately. A dataset property can have an empty name from `data-`. Carry a structured list or use the existing key iterator for that surface if a single empty key would otherwise equal an empty list. Preserve symbol fall-through and prototype shadowing. Convert dataset dash and ASCII case patterns directly on units.
6. For serialization retain stable ordering. Compare names by decoded code points, assigning an isolated unit its numeric surrogate value in the ordering. This preserves scalar UTF-8 lexical order including supplementary characters and distinguishes isolated units. Write original units to the output. Port the current `is_safe_attr_name` guard to the same rejected ASCII set. Keep guard policy separate from DOM name validation. The guard does not exclude a surrogate.

### Hash compatibility and impact check

At `799f0c30` both `DomString` and its private storage enum derive Hash. K changes the outer implementation globally. The scalar query and an owned scalar key must feed the same hash input to the same builder. Keep canonical scalar construction from well-formed units and structural equality. A hash collision between different spellings never implies equality. Do not depend on fixed numeric hash outputs or iteration order of hash tables.

Base check: `rg -U -n '(HashMap|HashSet|IndexMap|IndexSet)\s*<\s*(?:&\s*)?(?:elidex_plugin::)?DomString\b' crates -g '*.rs'` found no explicit direct keys. Replacing DomString with String in the search gives positive controls in `AttrEntityCache` and the custom-element registry. This search misses inferred types, aliases, nested keys and outer derived hashes. Repeat after V and inspect those uses plus any persisted hash, custom hasher and ordering assumptions before changing Hash. V's first-slot index is a concrete downstream user. Include the ordered Attributes map, AttrEntityCache and observed-name membership set introduced in K. Keep membership tests and insertion order independent of bucket placement.

Test with the same build hasher for str, borrowed query and owned keys made from UTF-8 or units, including empty, ASCII, BMP and supplementary strings. Exercise insert, overwrite through equivalent construction, resize, lookup and removal in both IndexMap and HashMap. Include H, L, R and a pair split then rejoined, and a constant-hash test forcing all candidates into one bucket. Repeat the slot, registry and cache tests after the hash change. Compare stored pairs and results, never hash inequality.

Before K, send the updated impact list to PM for scheduling. Recheck the oversized VM files identified in V at the new base, including `mod.rs`, `object_kind.rs` and `well_known.rs`. Expect existing wrapper fields and static IDs to suffice. If a touch is necessary, evaluate the split rule before changing that file. Add the exact-key versus UTF-8 lookup control from V to [Script architecture](../architecture/script.md) and the Wasm host tests. A UTF-8 FFFD request selects R only, even if H was inserted first.

### Namespace boundary

The supported attribute map still stores one local spelling per entry. A direct literal colon stays literal. Use current behavior for supported NS entry points. Do not synthesize namespaces or new prefix state from a colon. Namespace identity and non-null writer dispatch belong to `#11-attribute-namespace-model`. P tests the existing local-only collision independently.

### Context names and the remaining producer

Extend V's fragment mode decision to unpaired context keys. Encode those keys with the same transport as context values and source. Test scalar recovery with literal marker data under a context whose only isolated unit is in a key. A key consisting of encoding plus D800 must not activate MathML integration. In this slice the recovery exit still supplies the existing PM 1773 projected key as a scalar input to the new map. Only P removes that producer's first-spelling rule.

## §2. Coupled invariants

A = key validation and resolution. B = ordered identity and lifetime. C = filtered effects.

- A × B. HTML uppercase and lowercase spellings with identical trailing units find one Attr. D800 and FFFD always find distinct Attrs. Foreign uppercase and lowercase remain different.
- A × C. Filters compare the actual event name to the supplied list. No folding or lossy replacement of a filter entry. Validate failure before effects.
- B × C. Replace, remove and re-add one colliding-looking spelling while observing its sibling. Only the selected key's wrapper detaches, only matching filters fire and the record retains its name after subsequent changes.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 DOMString | convert key | exact sequence, exception | VM marshalling | yes | yes |
| Web IDL §3.9 Legacy platform objects | named property exposure | string, index, prototype, symbol | named map and dataset | no | yes |
| DOM §1.4 Name validation | valid attribute local name | empty, forbidden ASCII, allowed units | validate_attribute_name | yes | yes |
| DOM §4.5 Interface Document | createAttribute | validation and document case | constructor | yes | yes |
| DOM §4.9 Interface Element | resolve and mutate | HTML, foreign, missing, present | resolver and attributes | yes | yes |
| DOM §4.9.1 Interface NamedNodeMap | item and named access | ordered, out of bounds, replacement | named_node_map.rs | no | yes |
| DOM §4.9.2 Interface Attr | live or detached Attr | owner, name and localName | AttrData and wrapper | yes | yes |
| DOM §4.3.2 Queuing a mutation record | filter | missing, empty, match, miss | observer registry | yes | yes |
| DOM §4.3.3 Interface MutationRecord | attributeName | exact or null | record materialization | yes | yes |
| HTML §3.2.6.6 Embedding custom non-visible data with the data-* attributes | dataset property mapping | empty suffix, ASCII and unpaired | element/attrs.rs | yes | yes |
| HTML §4.13.4 The CustomElementRegistry interface | observedAttributes | registration | registry.rs | yes | yes |
| HTML §4.13.5 Upgrades | upgrade | previous names | upgrade.rs | yes | yes |
| HTML §4.13.7 Custom element reactions | enqueue reaction | membership match or miss | consumer.rs | yes | yes |
| HTML §13.3 Serializing HTML fragments | emit attribute name | stable sort, safe-name guard | markup.rs | yes | yes |

## §4. Acceptance

Use the same matrix on direct handlers and public JavaScript. Define H, L, R and P as the names formed by prefixing lowercase a to D800, DC00, FFFD and D83D DE00 respectively. Set H, R, L, P in that order with unique values. Overwrite H using uppercase A in HTML. Require four entries in the original order, exact values, live H identity via getAttributeNode and NamedNodeMap, and independent R identity. Check has, missing lookup, forced and unforced toggle, getAttributeNames, item at the length boundary, iteration, removal through the node and named paths, detached value edits, reattachment, clone and order after re-add. Repeat the case split on SVG and MathML. Compare every returned unit. Invalid names include each forbidden character next to H. Verify the exception, no mutation and no record. Add a throwing value coercion and observe argument order.

Observe only H, write R and H, then remove H. Expect H add and remove only, with exact name and old values. Repeat via takeRecords, normal delivery and custom-element callbacks including upgrade. Use `data-x-foo` followed by H or R to exercise enumeration and round trip. Include `data-`, `data-X` in a foreign context, a dash-lowercase setter rejection and a symbol. Serialize a pair of keys whose order differs under UTF-16 and UTF-8 ordering and verify scalar stability. Exercise both insertion orders of H and R. Raw parser ingress remains P's acceptance gate.
