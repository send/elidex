# V — exact attribute values for existing keys

Part of the [attribute program](2026-12-attribute-code-units-umbrella.md), after S. Supply the same attribute name with distinguishable values D800, FFFD and DC00. The base failure is a scalar conversion in `element/props.rs::SetAttribute` through `util.rs::require_string_arg` followed by String storage. Reproduce first through a direct handler and a VM setter. This PR keeps the existing key coordinate. K changes that coordinate and P changes recovered parser input.

## §1. The value path

1. In elidex-ecs specialize `Attributes` to an ordered map of String keys and `DomString` values. Replace the attribute instantiation of the shared string-map macro. Use exact borrowed reads and iteration, owned old values on replacement and removal, and exact owned copies at the DOM boundary. Scalar literals enter via lossless construction. Preserve `None` for absence. Do not treat a failed `as_scalar` as absence. Make the type change visible at callers so a surviving implicit projection fails compilation.
2. Carry values through `AttrData.value`, `AttributeWrite.old_value`, `write_attribute_no_dispatch`, `sync_cached_attr_value`, non-dispatching reconciliation, removal and `MutationEvent::AttributeChange`. One component write captures the old value. A failed target leaves no observable change. An attached Attr reads the current value. Capture exact detached snapshots before losing the owner link. Copy the attribute list in `dom/tree_clone.rs` independently of materialized Attr identities. Keep the owner document and existing adoption path.
3. Replace the value in queued `Mutation::SetAttribute` and the inputs to `apply_set_attribute` and `attribute_record`. Keep the existing session and mutation dispatcher ownership of records, versions and callbacks. Convert a VM argument once in binding order, then supply `require_dom_string_arg` to the shared operation. For returning strings use exact pool units. Cover `element/props.rs`, `element/attrs.rs`, `char_data/attr.rs`, Attr nodeValue/textContent, `element_attrs.rs`, `attr_proto.rs`, `named_node_map.rs` and dataset. Consolidate attached, detached and replaced snapshots on the same exact conversion. Verify conversion that mutates the receiver before the setter reads the old value.
4. Preserve optional old/new values in elidex-custom-elements `consumer.rs`, `reaction.rs`, `upgrade.rs` and the VM callback argument builder. The observer record already holds a DomString old value in script-session. Audit its copy in elidex-api-observers and JS takeRecords and callback delivery. A missing old value stays null. Keep existing scheduling and same-value write effects.
5. In `element/markup.rs` emit exact values with attribute-mode escaping. Adapt `escape_attr` to append units to the existing serializer buffer. Escape delimiters and NBSP according to HTML §13.3. Leave isolated units unchanged. Keep the existing safe-name policy and stable order. Rendering a markup string and parsing it back are separate tests. The latter reaches the exact parser exit in P.

### Consumers that must move with values

| Role | Required treatment and control |
|---|---|
| DOMString reflection and transformations | Migrate value-bearing reflectors reached through `attr_get`, `attr_set`, `reflected_string_get` and `reflected_string_set`, dataset values, className and DOMTokenList. Tokenize ASCII whitespace and join at the unit level. Mutating a second token must preserve the first isolated unit. Preserve the distinct IDL rules of URL, boolean, numeric and enumerated reflectors. |
| Equality and indexing | Use the exact sequence for ID lookup, reflected id, HTMLCollection `named_item`, class tokens, form associations, option value/label and select matching, slot and slot-name comparison. Replace the scalar slot index in `dom/slot/projection.rs::discover_slots` and both comparisons in the read and invalidation paths. Keep the first matching slot and existing assignment phases. No projection before a comparison with a scalar key either. |
| Derived state | Follow `advance_attribute_version`, `slot_attribute_changed`, `reconcile_attribute_derived_components`, form control initialization, reset and dirty-state rules, option fallback, custom element upgrade, event handler source and CSSOM invalidation. Preserve the attribute even when a derived grammar normalizes its own value. Inspect inline and indirect reads, including cached state and clone hooks. |
| Scalar consumers | Use `as_scalar` for exact keyword checks where an unpaired value cannot match. Convert explicitly at the consuming USVString, parser preprocessing, layout, accessibility, renderer or UTF-8 ABI boundary. Document whether each is normative or an engine limitation. Never reuse a display string for a DOM comparison. Wasm `host/funcs.rs` continues accepting UTF-8 and projecting only at its UTF-8 result boundary. |

Use the umbrella searches and type errors to classify remaining direct readers in core, style, layout, rendering, API, shell and script crates. Record each exceptional projected sink and its control. Program approval covers value transport and its direct consequences. If a consumer requires new platform semantics, return the concrete boundary to PM before extending it.

### Context consumed by the scalar parser

This PR must compile the fragment context reader against exact values. In `parse_html_fragment_checked` inspect source and current context before preparing the backend input. Select escaped mode when either the source or any context value has unpaired units. Escape literal U+0080 in every field including an otherwise scalar source under this mode. Reuse the same iterator encoder for context values and source and the same decoder at exit. Keep the full comparison inside the strict context reader exact. An unpaired encoding value cannot equal an ASCII integration keyword. At this stage parser-produced pairs still use #983's projection until P. Test a scalar malformed fragment with a literal marker and payload against a context with an isolated unit. Verify text and the stored context attribute independently. Keep the old scalar fast path when none of the inputs needs encoding.

## §2. Coupled invariants

A = exact values and absence. B = identity and synchronous mutation. C = reactions and derived data.

- A × B. Replace an attached Attr then mutate the old detached node. Compare both snapshots, the live owner and a clone unit by unit.
- A × C. D800 and FFFD select different IDs, slots and option values, even when rendering looks identical. Preserve the distinction in callback arguments.
- B × C. Capture oldValue at the write, including equal writes. Verify immediate readback before the checkpoint and exactly one corresponding record per successful operation, with no duplicate dispatch from cache synchronization.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 | convert value | isolated, pair, null conversion policy | VM and direct handler | yes | yes |
| DOM §4.9 | handle attribute changes | append, replace, change, remove | attribute.rs and session | yes | yes |
| DOM §4.9.2 | Attr value | attached versus detached | char_data/attr.rs | yes | yes |
| DOM §4.4 | clone and node value | copied attributes, Attr node | tree_clone.rs and bindings | yes | yes |
| DOM §4.3.2 | queue oldValue | requested, omitted, absent | mutation record | yes | yes |
| DOM §4.2.2.3 | find a slot | default, first exact name, missing | slot/projection.rs | yes | yes |
| DOM §4.2.4 | getElementById | distinct id values | id lookup | yes | yes |
| DOM §4.2.10.2 | namedItem | id, name, missing | live_collection | yes | yes |
| DOM §7.1 | token set updates | token, delimiter, duplicate | class_list.rs | yes | yes |
| HTML §2.6.1 | reflect | DOMString and derived readers | element_attrs.rs | no | yes |
| HTML §3.2.6.6 | dataset | property read and write | dataset.rs | yes | yes |
| HTML §4.10.5 | input state | default and dirty | form reconciliation | no | yes |
| HTML §4.10.7 | select value | match or miss | select binding | yes | yes |
| HTML §4.10.10 | option value | absent, empty, explicit | option binding | yes | yes |
| HTML §4.13.5 | upgrade | existing observed attribute | upgrade.rs | yes | yes |
| HTML §4.13.7 | callback arguments | add, remove, replace, change | reaction.rs | yes | yes |
| HTML §13.3 | attribute mode | escaped and ordinary units | markup.rs | yes | yes |

## §4. Acceptance

For the exact vector [D800, 0026, 0022, 00A0, DC00, D83D, DE00, FFFD, 0000] assert lengths and every unit through set/get, Attr.value, nodeValue, textContent, NamedNodeMap, dataset, clone and serializer. NUL here is a value, never a key. Check escaped output directly because tokenization treats literal NUL separately. Repeat with missing, present-empty, D800-only and FFFD-only inputs. Verify live wrappers and detached snapshots through both handler tests and VM evaluation.

Observe add D800, write D800 again, change to FFFD, remove and remove again. Expect old values null, D800, D800, FFFD with old-value capture and nulls without it. The final absent remove produces nothing. Check ordered custom-element tuples including null at each absent end and an observed attribute present before upgrade. Exercise a failing coercion and a coercion performing a nested write. Check non-dispatching writes update cache state without a duplicate record.

Use sibling controls for ID/name, slot assignment, class token preservation, option fallback versus explicit label/value, and form reset. Compare the same attribute read through script after a scalar-only consumer runs. Require the shared operation and VM tests plus affected-crate tests to pass before K.
