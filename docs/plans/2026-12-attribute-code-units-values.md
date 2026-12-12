# V — exact attribute values for existing keys

Part of the [attribute program](2026-12-attribute-code-units-umbrella.md), after S. Supply the same attribute name with distinguishable values D800, FFFD and DC00. The base failure is a scalar conversion in `element/props.rs::SetAttribute` through `util.rs::require_string_arg` followed by String storage. Reproduce first through a direct handler and a VM setter. This PR keeps the existing key coordinate. K changes that coordinate and P changes recovered parser input.

## §1. The value path

1. In elidex-ecs specialize `Attributes` to an ordered map of String keys and `DomString` values. Replace the attribute instantiation of the shared string-map macro. Use exact borrowed reads and iteration, owned old values on replacement and removal, and exact owned copies at the DOM boundary. Scalar literals enter via lossless construction. Preserve `None` for absence. Do not treat a failed `as_scalar` as absence. Make the type change visible at callers so a surviving implicit projection fails compilation.
2. Carry values through `AttrData.value`, `AttributeWrite.old_value`, `write_attribute_no_dispatch`, `sync_cached_attr_value`, non-dispatching reconciliation, removal and `MutationEvent::AttributeChange`. One component write captures the old value. A failed target leaves no observable change. An attached Attr reads the current value. Preserve exact units in the snapshots each existing path produces on removal or returns on replacement. Copy the attribute list in `dom/tree_clone.rs` independently of materialized Attr identities. Keep the owner document and existing adoption path.
3. Replace the value in queued `Mutation::SetAttribute` and the inputs to `apply_set_attribute` and `attribute_record`. Keep the existing session and mutation dispatcher ownership of records, versions and callbacks. Convert a VM argument once in binding order, then supply `require_dom_string_arg` to the shared operation. For returning strings use exact pool units. Cover `element/props.rs`, `element/attrs.rs`, `char_data/attr.rs`, `element_attrs.rs`, `attr_proto.rs`, `named_node_map.rs` and dataset. Use the same exact conversion for live values and existing snapshots. In the VM Attr.value setter validate the receiver first and keep its identity. Perform Web IDL §3.2.10 DOMString conversion once. On success look up the same AttrState again before applying DOM §4.9.2 set an existing attribute value. Read attachment, owner and qualified name from that fresh state. A same-name attribute on the element cannot establish attachment. Update a detached snapshot locally or use the attached write path with the old value at write time. Propagate a conversion exception before any outer write.
4. Preserve optional old/new values in elidex-custom-elements `consumer.rs`, `reaction.rs`, `upgrade.rs` and the VM callback argument builder. The observer record already holds a DomString old value in script-session. Audit its copy in elidex-api-observers and JS takeRecords and callback delivery. A missing old value stays null. Keep existing scheduling and same-value write effects.
5. In `element/markup.rs` emit exact values with attribute-mode escaping. Adapt `escape_attr` to append units to the existing serializer buffer. Escape delimiters and NBSP according to HTML §13.3. Leave isolated units unchanged. Keep the existing safe-name policy and stable order. Rendering a markup string and parsing it back are separate tests. The latter reaches the exact parser exit in P.

### L3 handoff

L3 owns connecting Attr.nodeValue and Attr.textContent to the value operations in both models under `#11-attr-node-value-text-content-unwired`. L3 also owns the lifetime of a reference held across replacement or removal and re-addition, cache invalidation for that reference, and direct Attr handler generation of session observer records under `#11-dom-api-attr-entity-model-unification`. V leaves those identity rules intact. The VM setter must still respect an explicit detach or reattachment that the current model already performs during conversion.

### Consumers that must move with values

| Role | Required treatment and control |
|---|---|
| DOMString reflection and transformations | Migrate value-bearing reflectors reached through `attr_get`, `attr_set`, `reflected_string_get` and `reflected_string_set`, dataset values, className and DOMTokenList. Tokenize ASCII whitespace and join at the unit level. Mutating a second token must preserve the first isolated unit. Preserve the distinct IDL rules of URL, boolean, numeric and enumerated reflectors. |
| Equality and indexing | Use the exact sequence for ID lookup, reflected id, HTMLCollection `named_item`, class tokens, form associations, option value/label and select matching, slot and slot-name comparison. Replace the scalar slot index in `dom/slot/projection.rs::discover_slots` and both comparisons in the read and invalidation paths. Keep the first matching slot and existing assignment phases. No projection before a comparison with a scalar key either. |
| Derived state | Follow `advance_attribute_version`, `slot_attribute_changed`, `reconcile_attribute_derived_components`, form control initialization, reset and dirty-state rules, option fallback, custom element upgrade, event handler source and CSSOM invalidation. Preserve the attribute even when a derived grammar normalizes its own value. Inspect inline and indirect reads, including cached state and clone hooks. |
| Scalar consumers | Use `as_scalar` for exact keyword checks where an unpaired value cannot match. Convert explicitly at the consuming USVString, parser preprocessing, layout, accessibility, renderer or UTF-8 ABI boundary. Document whether each is normative or an engine limitation. Never reuse a display string for a DOM comparison. Wasm `host/funcs.rs` continues accepting UTF-8 and projecting only at its UTF-8 result boundary. |

Use the umbrella searches and type errors to classify remaining direct readers in core, style, layout, rendering, API, shell and script crates. Record each exceptional projected sink and its control. Program approval covers value transport and its direct consequences. If a consumer requires new platform semantics, return the concrete boundary to PM before extending it.

### Handler source and Wasm strings

Follow dynamic changes through `event_handler_consumer.rs` and creation, insert and first-bind processing through `event_handler_processing`. Change `set_inline_handler`, `UncompiledHandler.source`, listener set/read/take operations and the Compile payload of `HandlerReconcile` to exact DomString. In `vm/host/event_handler_attrs.rs`, only the Compile arm of `ensure_event_handler_current` calls `event_handler_source_for_vm` (NEW), a private conversion from borrowed DomString to scalar Cow immediately before `lazy_compile_handler`. Mark the loss with `#11-vm-source-text-code-points` and the final X37 PR as receiver, paired with the inline script method `source_for_vm` on `ResolvedScript` in `elidex-navigation/src/loader.rs`. Keep listener policy and compiler scheduling unchanged. Do not create another source type.

Test a quoted isolated unit beside a valid pair in an onclick value. Inspect exact pending units before dispatch, after suppressed reconciliation and when taken for compilation. Suppression keeps the source. Compile takes it once. Assert replacement only at the named adapter, re-read exact content afterward and check removal and replacement before compilation. Exercise dynamic and pre-bind paths in V and add recovered markup in P.

Update [Script architecture](../architecture/script.md) under `elidex-wasm-runtime` → Host functions in V. Document the engine-defined UTF-8 attribute ABI in `host/funcs.rs` including checked UTF-8 input, the packed result, and replacement of isolated units only on output. Test a valid supplementary input, invalid byte input with no write, and a Wasm read of a script-written D800 followed by exact script readback. K extends the same paragraph to keys. UTF-8 cannot spell an isolated key and an FFFD lookup must never alias it.

### Impact check before implementation

Report the shared files to PM before V. Recount files at the implementation base. At 799f0c30, `vm/mod.rs` (2758 lines) holds the Attr state table, `vm/object_kind.rs` (1602) identifies the wrapper kind and `vm/well_known.rs` (1583) provides static member names. Existing StringIds and static names should let these files stay untouched. Before any edit evaluate cohesion and land an independent prerequisite split where a real seam exists. Repeat for oversized test files. Keep the entity and VM identity paths distinct and check live reads and explicit removal snapshots in both before any reuse of the key.

### Context consumed by the scalar parser

This PR must compile the fragment context reader against exact values. In `parse_html_fragment_checked` inspect source and current context before preparing the backend input. Select escaped mode when either the source or any context value has unpaired units. Escape literal U+0080 in every field including an otherwise scalar source under this mode. Reuse the same iterator encoder for context values and source and the same decoder at exit. Keep the full comparison inside the strict context reader exact. An unpaired encoding value cannot equal an ASCII integration keyword. At this stage parser-produced pairs still use #983's projection until P. Test a scalar malformed fragment with a literal marker and payload against a context with an isolated unit. Verify text and the stored context attribute independently. Keep the old scalar fast path when none of the inputs needs encoding.

## §2. Coupled invariants

A = exact values and absence. B = attachment at write time. C = reactions and derived data.

- A × B. On replacement compare only the operation result and the current owner's value. Test a detached write separately after explicit removal. Re-read attachment after a script conversion even when the name is unchanged.
- A × C. D800 and FFFD select different IDs, slots and option values, even when rendering looks identical. Preserve the distinction in callback arguments.
- B × C. Check synchronous readback. Count session records only for the existing record-producing VM Element attribute natives and attached writes routed through them. Ordinary writes including equal writes produce one record. Reinstalling the identical attached Attr, updating a detached snapshot and removing an absent name each produce zero. ECS MutationEvent dispatch is distinct from session record production. Check only values on direct Attr handlers.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 DOMString | convert value | isolated, pair, null conversion policy, reentry, throw | VM and direct handler | yes | yes |
| DOM §4.9 Interface Element | handle attribute changes | append, replace, change, remove | attribute.rs and session | yes | yes |
| DOM §4.9.2 Interface Attr | Attr.value | attachment after conversion, detached snapshot | attr_proto.rs and char_data/attr.rs | yes | yes |
| DOM §4.4 Interface Node | clone an element | copied attribute list | tree_clone.rs | yes | yes |
| DOM §4.3.2 Queuing a mutation record | queue oldValue | requested, omitted, absent, no-op | VM attribute natives and session | yes | yes |
| DOM §4.2.2.3 Finding slots and slottables | find a slot | default, first exact name, missing | slot/projection.rs | yes | yes |
| DOM §4.2.4 Mixin NonElementParentNode | getElementById | distinct id values | id lookup | yes | yes |
| DOM §4.2.10.2 Interface HTMLCollection | namedItem | id, name, missing | live_collection | yes | yes |
| DOM §7.1 Interface DOMTokenList | token set updates | token, delimiter, duplicate | class_list.rs | yes | yes |
| HTML §2.6.1 Reflecting content attributes in IDL attributes | reflect | DOMString and derived readers | element_attrs.rs | no | yes |
| HTML §3.2.6.6 Embedding custom non-visible data with the data-* attributes | dataset | property read and write | dataset.rs | yes | yes |
| HTML §4.10.5 The input element | input state | default and dirty | form reconciliation | no | yes |
| HTML §4.10.7 The select element | select value | match or miss | select binding | yes | yes |
| HTML §4.10.10 The option element | option value | absent, empty, explicit | option binding | yes | yes |
| HTML §4.13.5 Upgrades | upgrade | existing observed attribute | upgrade.rs | yes | yes |
| HTML §8.1.8.1 Event handlers | handler value | pending, suppressed, taken, cleared | listener and compiler adapter | yes | yes |
| HTML §4.13.7 Custom element reactions | callback arguments | add, remove, replace, change | reaction.rs | yes | yes |
| HTML §13.3 Serializing HTML fragments | attribute mode | escaped and ordinary units | markup.rs | yes | yes |

## §4. Acceptance

For the exact vector [D800, 0026, 0022, 00A0, DC00, D83D, DE00, FFFD, 0000] assert lengths and every unit through set/get, Attr.value, NamedNodeMap, dataset, clone and serializer. NUL here is a value, never a key. Check escaped output directly because tokenization treats literal NUL separately. Repeat with missing, present-empty, D800-only and FFFD-only inputs. Check live values and detached values after explicit removal through both handler tests and VM evaluation. On replacement of D800 by FFFD check only the result (VM setAttributeNode and NamedNodeMap.setNamedItem return a snapshot with D800, direct setAttributeNode currently returns null) and the current element's FFFD. Make no assertions on a pre-existing reference across replacement. Clone the owning element. Standalone Attr cloning belongs to L3.

### VM record counts

Observe one element with one attributes observer. Drain setup records before each case. With the existing VM Element attribute natives, observe add D800, write D800 again, change to FFFD, remove and remove again. Expect old values null, D800, D800, FFFD with old-value capture and nulls without it. The final absent remove produces nothing. Check one record for an ordinary replacement, zero for setting the same attached Attr again and zero for a detached value write. For the direct Attr handlers test values only. Check ordered custom-element tuples including null at each absent end and an observed attribute present before upgrade. Check non-dispatching writes update cache state without a duplicate record.

### Reentrant VM Attr.value setter

Use a fresh setup per case with old-value capture. Distinguish the effects of the right-hand side's `toString` from those of the outer setter. Check conversion runs once.

- Start with attached `a` for x=DC00. During conversion remove x and add x=FFFD, then return D800. The explicit removal detached `a`. Its value becomes D800 and the element keeps FFFD. Only the two inner operations record, with old values DC00 and null.
- Start with x absent and `a` detached from that same element with value FFFD. During conversion reattach `a` with setAttributeNode and return D800. Both reads give D800. The inner append records null and the outer write records FFFD, in order.
- Start attached at DC00. During conversion set x to FFFD and return D800. The inner and outer records carry DC00 and FFFD respectively. Repeat with a throw after the inner write. Propagate the exception, keep FFFD and only the inner record with DC00. A throw before any inner mutation leaves DC00 and zero records.

### Related consumers

Use sibling controls for ID/name, slot assignment, class token preservation, option fallback versus explicit label/value, and form reset. Compare the same attribute read through script after a scalar-only consumer runs. Require the shared operation and VM tests plus affected-crate tests to pass before K.
