# Apply splitText with exact offsets and ordered effects

## §1. Operation

The VM checks the Text receiver (including CDATASection) and required argument before coercion. Convert only the first argument with ToUint32. Propagate any thrown JS value unchanged. After coercion, pass the receiver entity and one normalized unsigned 32-bit offset to the registered splitText operation via invoke_dom_api. Read the current data and parent inside the operation, since valueOf can change either.

The registered SplitText::invoke accepts one offset as a numeric value representing an integer in [0, 4294967295]. Reject missing, nonnumeric, nonfinite, fractional, negative or too-large inputs with TypeError before mutation. Widen the checked offset to the primitive’s index type at the call. A valid offset exceeding the current length produces IndexSizeError through the existing DOMException bridge.

The engine-independent split_text_at_offset primitive returns the fresh tail entity and ordered records. The handler interns its wrapper and enqueues each record once in SessionCore. For VM calls the existing bridge drains that queue once. Direct handler tests inspect the returned wrapper and session queue. Range.insertNode keeps calling the primitive directly and owns the records returned to that caller.

Take head and tail from the units landed by the first PR. Allocate a fresh Text in the original node document, including for a CDATA receiver. Insert before the exposed next sibling, emit the existing split event, then replace the tail of original data with empty data. Detached nodes still undergo replacement. Preserve the ordered childList and characterData effects through the session boundary. Internally invalid structure should follow the existing error path; report any partial observable mutation on a supported input during review.

## §2. Coupled invariants

- Coercion × units. Explicit undefined converts to zero; omission throws before the operation. Size is measured in units after coercion.
- Units × ranges. A parented endpoint beyond the split moves to the new node with the split offset subtracted; equality stays on the original. On an orphan the replacement clamps the endpoint on the original.
- Coercion × effects. A failed conversion or bounds check adds no effects of the split. A successful split delivers the child insertion before truncation.

**Owner of offsets.** The [tidx plan](2026-12-tree-model-tidx-range-position-derivations.md) §0.2 row 2(c) identifies split_text_at_offset as the event producer and LiveRangeBridge::after_split_text as the consumer for the parent equality case. Preserve this division. Generic insertion adjusts offsets greater than the insertion index. The split event adjusts the equal parent slot and migrates node endpoints before truncation. L3 §0.1 / §4.1 owns tree-position reads; §0.2 row 4 owns the disposition of the optional index. The existing wide split control exercises this contract. Route a required contract change to PM while L3 is paused.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.7.7 | non-static operation receiver | require an object implementing Text before overload resolution or offset conversion | VM method | yes | yes |
| Web IDL §3.6 | overload steps 1–5 with required offset and no default | truncate extra arguments before conversion; omission leaves no candidate and throws TypeError; explicit undefined is supplied | VM method | yes | yes |
| Web IDL §3.2.4.6 | ConvertToInt(V, 32, unsigned) | neither Clamp nor EnforceRange applies | VM offset | yes | yes |
| ECMA-262 §7.1.4 | ToNumber | observe reentrant coercion and propagate abrupt completion | VM offset | yes | yes |
| ECMA-262 §7.1.9 | ToUint32 | NaN, infinities and signed zero yield 0; otherwise truncate toward zero and reduce modulo 2³² | VM offset | yes | yes |
| WHATWG DOM §4.11 | split steps 1–6 | only offset greater than length throws IndexSizeError; take the substring and create a fresh Text in the same document | shared split | yes | yes |
| WHATWG DOM §4.12 | CDATASection inherits Text | split accepts CDATASection and creates a Text tail | receiver and shared split | yes | yes |
| WHATWG DOM §4.2.3 | insert step 5, split step 7.1 | parent required; for a non-null reference child increment parent offsets strictly above its index | insertion | yes | yes |
| WHATWG DOM §4.11 | split steps 7.2–7.5 | with a parent, migrate endpoints on the original strictly beyond the split and increment parent endpoints equal to index + 1, including append | live range bridge | yes | yes |
| WHATWG DOM §4.10 | substring and replace data | split steps 8–9 also apply detached and at count zero; replace step 4 queues the old value, steps 8–9 clamp endpoints in (offset, offset + count] | shared split and records | yes | yes |
| Web IDL §3.2.10 | DOMString result | preserve isolated code units when reading data and oldValue in JS | VM binding | yes | yes |

HTML §13.2.3.5 applies to the umbrella’s markup-input PR 4. PR 2 operates directly on existing Text nodes.

## §4. Acceptance

Direct handler rejection tests exercise the VM-defined numeric transport contract. Web IDL conversion applies at the public JavaScript entry.

- **JS dispatch and exception identity.** Borrow splitText from a Text instance and call it on a plain object with a counting valueOf offset. Require a JS TypeError and zero conversions. With a valid receiver, omission throws TypeError, explicit undefined splits at zero, and an extra argument’s conversion hook stays untouched. With length 2, offset 3 and −1 throw a DOMException with name IndexSizeError; 1.9 splits at 1 and 2³² splits at zero. Check NaN, infinities and signed zero at zero. For omission and bounds failure check the original tree, Range endpoints and empty observer queue.
- **Reentrant conversion.** Have valueOf shorten the original data before returning an offset and verify bounds against the new length. Separately move the Text from parent A to B during conversion and return a valid offset. Identify the move’s records separately; the split’s childList targets B and its added node is the returned tail immediately following the head in B. If valueOf mutates the tree and throws a sentinel, the caller receives that same value, the hook’s change remains, and no split records or new tail appear.
- **Dispatch and records.** For JS and direct registered-handler calls, inspect the returned wrapper and verify identical records in order: an attached split queues exactly childList (parent, added tail), then characterData (original); an orphan queues only characterData. Use original units [D800, 0041, DC00] with characterDataOldValue enabled. Check all three old units via JS charCodeAt and via units in the handler queue. The Range.insertNode fixture in vm/tests/tests_mutation_observer/range_ops.rs must deliver exactly three records: tail insertion, head truncation, then insertion of the requested node.
- **Direct handler rejection.** For each raw numeric input (1.9, NaN, −1, 2³²), start with an attached Text containing “ab” and an empty session notification queue. Invoke the registered splitText handler directly. Require TypeError, the original Text still containing “ab”, the same parent child sequence by identity and order, and an empty notification queue. This detects an accidental split at offset 1 for 1.9 or offset 0 for NaN.
- **Text identity and units.** Retain controls for [D83D, DE00] split at 0, 1 and 2, empty data and detached Text, including the zero-count characterData record. In the existing CDATA fixture, read the original head through textContent and the tail through Text.data. Check each half by code unit, a fresh tail of nodeType 3 with the original ownerDocument, and identity between the returned wrapper and inserted sibling. PR 2 owns the split receiver check; PR 3 reuses it and owns CDATA support in CharacterData getters.
- **Live ranges.** For children [a,t,b], check parent offsets 1, 2 and 3 become 1, 3 and 4. Check starts and ends on t below, equal to and above the split, detached endpoint clamping, and the existing wide-sibling and shadow-host controls.
