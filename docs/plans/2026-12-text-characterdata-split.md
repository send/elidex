# Apply splitText with exact offsets and ordered effects

## §1. Operation

Use the existing engine-independent split_text_at_offset under a shared session operation. Route VM and registered DOM split dispatch through that operation; Range insertion may call the same algorithm and must retain the records it already consumes. Keep a single owner for delivery to each calling agent. At the JS entry check the Text receiver and required argument, convert the supplied value to unsigned long, propagate conversion exceptions, then obtain current data and parent. A valueOf hook can mutate either. Map the shared bounds error to the actual IndexSizeError DOMException. At base native_text_split_text defaults an absent argument to undefined and maps bounds to RangeError.

Take head and tail from the units landed by the first PR. Allocate a fresh Text in the original node document, including for a CDATA receiver. Insert before the exposed next sibling, emit the existing split event, then replace the tail of original data with empty data. Detached nodes still undergo replacement. Preserve the ordered childList and characterData effects through the session boundary. Internally invalid structure should follow the existing error path; report any partial observable mutation on a supported input during review.

## §2. Coupled invariants

- Coercion × units. Explicit undefined converts to zero; omission throws before the operation. Size is measured in units after coercion.
- Units × ranges. A parented endpoint beyond the split moves to the new node with the split offset subtracted; equality stays on the original. On an orphan the replacement clamps the endpoint on the original.
- Coercion × effects. A failed conversion or bounds check adds no effects of the split. A successful split delivers the child insertion before truncation.

**Owner of offsets.** The [tidx plan](2026-12-tree-model-tidx-range-position-derivations.md) §0.2 row 2(c) identifies split_text_at_offset as the event producer and LiveRangeBridge::after_split_text as the consumer for the parent equality case. Preserve this division. Generic insertion adjusts offsets greater than the insertion index. The split event adjusts the equal parent slot and migrates node endpoints before truncation. L3 §0.1 / §4.1 owns tree-position reads; §0.2 row 4 owns the disposition of the optional index. The existing wide split control exercises this contract. Route a required contract change to PM while L3 is paused.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.6 | select applicable invocation | zero versus one argument, extra ignored | split native | yes | yes |
| Web IDL §3.2.4.6 | convert unsigned long | undefined, negative, fractional, wrapped, throwing coercion | split native | yes | yes |
| WHATWG DOM §4.11 | split 1–5 | bounds error or new Text in same document | shared split | yes | yes |
| WHATWG DOM §4.11 | split 6–7.1 | attached or detached, next sibling or append | session insert | yes | yes |
| WHATWG DOM §4.11 | split 7.2–7.5 | start and end, original beyond split, parent equal to index + 1 | existing range bridge | yes | yes |
| WHATWG DOM §4.11 | split 8–9 | replace even at end, return fresh wrapper | session effects and binding | yes | yes |

## §4. Acceptance

Split [D83D, DE00] at 1 and check D83D and DE00 independently. Repeat at 0 and 2, with empty data, CDATA and a detached Text. For children [a,t,b], check parent offsets 1, 2 and 3 become 1, 3 and 4. Check both endpoint directions on t, including equality, and exercise the existing wide sibling and shadow-host record controls. Observe childList then characterData, the original oldValue, and just characterData when detached. Missing argument and offset 3 must leave tree, ranges and observer queue untouched. Explicit undefined succeeds, −1 wraps and fails bounds, 2^32 succeeds at zero, throwing valueOf propagates its exception, and a coercion that changes data uses the new length. Exercise JS and the shared handler, then run existing Range insertion tests against the same split primitive.
