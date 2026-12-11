# Expose Text and CDATASection on Window

## §1. Binding and query

Build on the prototype objects installed by register_text_prototype. Install the Text and CDATASection interface objects with matching prototype/constructor links and interface-object inheritance. Text is constructible with optional DOMString defaulting to the empty string, uses the current global's associated document, and returns its canonical wrapper. Calling without new throws. CDATASection has no public constructor operation. Verify realm ownership and retain the prototype chains established in #897. Define Text.prototype's own Symbol.toStringTag with value Text and the Web IDL descriptor.

Share the receiver classification for CharacterData members, including CDATASection. Check all currently supported implementing kinds and their payload producers; exercise Comment and processing-instruction behavior against the supported creation paths. Apply the Text receiver check to wholeText and splitText. Resolve the primary node wrapper before inspecting its kind. For wholeText put the query in the engine-independent DOM layer. Starting at the receiver walk exposed previous siblings to the first contiguous Text (including CDATA), then forward appending exact units until the first non-Text sibling or the end. A detached receiver returns its own data. Keep traversal on the node's tree; a shadow or slot relationship never establishes sibling adjacency.

## §2. Coupled invariants

### Implementation boundaries on the #962 tree

1. In `vm/host/text_proto.rs`, reuse the Text and CDATASection prototype objects created by `register_text_prototype`. The wrapper factory in `vm/host/elements.rs` already selects them. Attach the interface objects to those same prototypes, including the existing CharacterData parent chain. Use the VM's illegal-constructor mechanism for CDATASection. Test two independently installed Window realms for distinct interface objects and the correct owner document. A throwing string conversion must propagate the original exception before creating a Text node.
2. Replace the Text-or-Comment guard and the repeated missing-entity branches in `vm/host/character_data_proto.rs` with one receiver check before argument conversion. Exercise data (get/set), length, substringData, appendData, insertData, deleteData and replaceData. Verify a borrowed operation rejects an ordinary object and an Element with TypeError before invoking a side-effecting argument. For ProcessingInstruction distinguish wrapper dispatch (`host_data/engine_feature/entity_kind.rs`) from payload availability: exercise the kind with an ECS-backed fixture and record which public creation paths exist. The query's Text-only check includes CDATASection and stops at Comment or ProcessingInstruction.
3. Implement wholeText alongside the engine-independent CharacterData operations and expose it through a read-only accessor on the existing Text prototype. Use ordinary sibling links and one exact-unit accumulator for the run. Read the result without mutating the tree or enqueueing records. Check a long run of short siblings and an observer with an empty queue after the read. Reuse the splitText receiver classification from #962 and keep its conversion, exceptions and record delivery covered by the existing VM tests.

- Interface identity × branding. A CDATA wrapper inherits Text and CharacterData while retaining its own direct prototype and tag.
- Branding × traversal. Only a valid Text receiver enters the query; comments terminate a run even though they implement CharacterData.
- Interface identity × units. new Text preserves isolated units, and wholeText can rejoin two halves held by distinct Text subtypes.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG DOM §4.11 | Text constructor | omitted, undefined, supplied DOMString, throwing coercion | Window constructor | yes | yes |
| Web IDL §3.7.1 | interface object | Window exposure, constructible Text, illegal CDATA construction | realm installation | yes | yes |
| Web IDL §3.7.3 | prototype | inheritance, constructor link, own tag and descriptors | prototype setup | yes | yes |
| WHATWG DOM §4.12 | CDATASection inherits Text | CDATA and plain Text | canonical wrapper | yes | yes |
| WHATWG DOM §4.10 | inherited members | data, length, substring and all mutations | CharacterData receiver guard | yes | yes |
| WHATWG DOM §4.11 | wholeText getter | prior and following contiguous Text, empty, detached or interrupted | DOM query | yes | yes |

## §4. Acceptance

Through Window check descriptor flags, prototype chains, constructor identity and illegal invocations with ordinary and unrelated node receivers. Compare new Text(), new Text(undefined), new Text(null) and an isolated surrogate. Check ownerDocument and instance identity. Borrow each CharacterData member on a CDATA wrapper and check the real data and mutation record. In a mixed run Text("A"), CDATA("B"), empty Text, Text("C"), exercise wholeText from each position; a comment or element between B and C ends the run. Check a detached CDATA, a shadow boundary and paired halves split across siblings. Run the engine-independent query tests and VM integration tests, including the existing assignedSlot and prototype regressions.
