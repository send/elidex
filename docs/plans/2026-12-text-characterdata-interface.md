# CharacterData receivers and Text.wholeText

## §1. Scope after #962

PR 3 works on the existing instance prototypes. Install the read-only wholeText getter and Text's own Symbol.toStringTag in `vm/host/text_proto.rs`. Retain the CDATASection prototype and its own tag. Obtain the prototypes in tests from actual node wrappers, including an ECS-backed CDATASection.

PM 1770 transfers gate findings 1–3 to `#11-dom-interface-objects-exposure`. VM P4 owns the common installer in a standalone prerequisite PR. Publication follows all of R-JS → R-NAT → EventTarget → Node → CharacterData → Text → CDATASection. DOM-Codex owns standalone EventTarget construction under `#11-eventtarget-constructor`, with its own plan after the installer and R-NAT. PR 3 can land before either prerequisite. Verify the five global names remain absent in Window, DedicatedWorker and ServiceWorker.

The exposure unit owns constructor/prototype links, Window-only exposure of the Text interfaces, and Text construction with current-global document and NewTarget prototype selection. Its controls include subclass construction, canonical wrapper identity after insertion, and fallback to the NewTarget realm's prototype. It checks TypeError for bare Text calls and for both call and new on CDATASection. The separate IsConstructor classification belongs to `#11-webidl-interface-object-isconstructor`.

## §2. Implementation on the #962 tree

- **Receiver and binding state.** In `host/character_data_proto.rs` check the primary wrapper identity and binding state separately, following `host/slottable.rs`. In a bound VM accept Text, CDATASection, Comment and ProcessingInstruction for CharacterData. Only Text and CDATASection implement the Text members. Reject ordinary objects, unrelated nodes and secondary wrappers with TypeError before touching arguments. Preserve the VM-defined unbound results for retained primary CharacterData wrappers: empty data and substring, zero length, undefined for setter and mutation methods, without coercion. Preserve splitText's #962 path. Error messages are VM-defined.
- **Required arguments.** After validating a bound receiver, check the required count before converting any argument: one for appendData, two for substringData, insertData and deleteData, three for replaceData. Then convert left to right and use the existing registered handlers. Explicit undefined at an offset/count converts to zero and at an ordinary DOMString argument to the string "undefined". The data setter's LegacyNullToEmptyString maps null to the empty string.
- **ProcessingInstruction fixture.** The wrapper factory recognizes the kind, while the HTML parser skips PI and the base exposes no public PI factory. Construct a bare PI entity without TextContent or CommentData. Exercise brand success separately from the handler's InvalidStateError for absent data; assert unchanged siblings and no records on failure. Use the same kind as a wholeText stop. Public PI creation and replace-data attribute synchronization require a real PI producer and payload.
- **Read-only query.** Register wholeText in elidex-dom-api. Use `prev_exposed_sibling` to find the start of the contiguous Text/CDATA run and `next_exposed_sibling` to walk it in order, stopping at the first other exposed node. Extend one unit buffer from each payload, then call from_units once. The VM accessor brands the receiver and forwards the query. A detached Text returns its own data. Slot assignment never contributes siblings.

CSS-generated text currently enters the sibling chain as Text. After style resolution, generated brackets around a DOM Text containing "A" can therefore make wholeText return "[A]". The [render-constructs umbrella, §3.1](2026-12-render-constructs-out-of-dom-tree.md) owns this existing tree defect and the check that the result becomes "A" once generated content moves outside the DOM tree. The PR 3 traversal uses the exposed sibling APIs directly. Its wholeText acceptance fixtures use trees without generated pseudo-elements.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.7.3 | class string | own Text and CDATA tags, descriptor flags | text_proto | yes | yes |
| Web IDL §3.7.6 | attribute receiver | primary, unrelated, secondary; retained unbound compatibility | CharacterData accessors | yes | yes |
| Web IDL §3.7.7 | operation receiver | brand before arguments | CharacterData methods | yes | yes |
| Web IDL §3.6 | overload selection | omitted required argument vs explicit undefined | method entry | yes | yes |
| Web IDL §3.2.10 | DOMString | supplied undefined; legacy null on data setter | value conversion | yes | yes |
| WHATWG DOM §4.10 | data and replace data | Text, CDATA, Comment payloads; PI fixture tests brand, missing payload and traversal boundary only | CharacterData handlers | yes | yes |
| WHATWG DOM §4.11 | wholeText | contiguous exposed Text siblings in tree order, detached receiver | DOM query | yes | yes |
| WHATWG DOM §4.12 | inherited members | CDATA uses Text and CharacterData prototypes | canonical wrapper | yes | yes |

## §4. Acceptance

Obtain the wholeText getter from the own property descriptor on the prototype of a real Text wrapper. Call that getter with a Comment receiver and assert TypeError. Call it with the original Text receiver and check its data as a positive control.

1. Borrow every CharacterData getter, setter and operation on CDATA; check returned units and mutation records (count, target and oldValue). Retain ordinary Text and Comment controls. On an unrelated receiver check exception type before coercion. On a retained unbound wrapper check each VM-defined result in §2.
2. Exercise all five operations below required arity on CDATA, including insertData with a side-effecting offset and missing data. Assert TypeError, zero conversions, unchanged data and zero records in the same turn. Pair each with the full argument list containing explicit undefined and verify the converted offset, count or data. Check null on the data setter.
3. From each position of Text("A"), CDATA("B"), empty Text and Text("C"), expect "ABC". Check Comment, PI and Element boundaries and a detached CDATA. Attach a shadow root between appending light Text A and B: expect "AB" from both sides and only shadow data from inside the root. Check a slotted node follows its own siblings. Assert the value and an empty observer queue in the same turn.
4. Split a pair across Text and CDATA and verify length and both charCodeAt values. Start a long run with an isolated surrogate followed by short scalar siblings; check unit order, and inspect the implementation for one buffer and one final conversion. Verify wholeText has a getter and no setter, Text's own tag is non-writable, non-enumerable and configurable, and CDATA retains its own tag. Run the DOM query and VM tests alongside assignedSlot and splitText regressions.
