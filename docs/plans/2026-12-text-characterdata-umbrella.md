# Text and CharacterData binding conformance

Draft for structural review at base 71b725fb. PM 1518 / 1524 assigned the findings in #11-text-characterdata-binding-conformance. The observable failure motivating the storage change is splitting one supplementary character in half. Each result has length one today, but reading either unit returns FFFD. A length assertion alone cannot detect the defect.

## §1. Deliverables and review order

| PR | Observable result | Dependency |
|---|---|---|
| [Character data as code units](2026-12-text-characterdata-units.md) | Data, substring, replacement and saved old values survive a round trip with isolated surrogates. | First. Establish the ECS and script value contract. |
| [Split operation](2026-12-text-characterdata-split.md) | Required argument, exception identity, two exact halves and ordered updates agree through script and the shared operation. | Code-unit PR landed. |
| [Text prototype and CharacterData](2026-12-text-characterdata-interface.md) | Existing wrappers support CDATA's inherited members and the wholeText query. | After splitText. PM 1770 assigns interface publication to #11-dom-interface-objects-exposure after R-NAT and EventTarget. |
| Script markup producer (PR 4, outline below) | A literal isolated surrogate supplied by script reaches Text and Comment unchanged after strict rejection and recovery. | PR 1 landed. PRs 2 and 3 can land independently of PR 4. |

PM 1630 transfers `#11-dom-text-code-unit-fidelity` (PM 1316, plan required) from L3 to DOM-Codex. PR 1 owns its storage remedy, including exact CharacterData Range slicing. L3 had not started this remedy before the PM 1611 pause. Within the binding slot, only IMP 5 (splitting a surrogate pair) requires new storage. The other findings keep their existing PR assignments so each public entry lands with its complete acceptance tests.

PR 1 changes the CharacterData producers, their shared script transport, saved old values and all dependent readers together. A second live storage path would make the answer depend on which producer created a node. The PM 1396 attribute-value facet stays open on the storage slot for DOM-Codex to migrate attribute values and set/get marshalling to the same DOMString type. Form-control selection retains its own receiver, `#11-selection-mid-surrogate-fidelity`. Record the prototype and binding findings when the controls for PRs 1–3 pass; PM 1770 transfers the remaining interface publication checks to #11-dom-interface-objects-exposure. Track the attribute facet and the PM 1631 script-markup facet separately under the storage slot. PR 4 closes only the markup facet.

### PR 4 outline — script markup through HTML recovery (PM 1631)

**Handoff from PR 1.** Both parser tiers already construct ECS Text and Comment from the shared DOMString storage introduced by PR 1. PR 1 accepts well-formed scalar markup, including supplementary characters. Its one residual loss boundary is the VM's extraction of script markup as UTF-8. PM registers this as the “isolated surrogate at markup ingress, closed by PR 4” facet of `#11-dom-text-code-unit-fidelity`. Attribute values have their own PM 1396 facet.

**Producer and contract.** DOM-Codex owns Element and ShadowRoot innerHTML/setHTMLUnsafe, outerHTML, DOMParser(text/html) and insertAdjacentHTML including queued insertion. Fragment and document parsing take a sequence of code points that may contain surrogates and emit Text and Comment data as DOMString. Network decoding supplies scalar input to the same contract. Strict preprocessing recognizes a literal isolated surrogate as a parse error. Roll back the partial tree and replay the original input from its beginning through the single html5ever recovery adapter. Tree construction must preserve the recovered data, node order and observable effects. The VM, session and ECS see only the boundary contract.

**Recovery adapter design obligations.** The per-PR plan must identify the encoding and the point at which each output is decoded. Establish all four properties before implementation:

1. Round-trip every literal unit even when the source already contains the characters used by the encoding. Include tokenizer-generated characters from numeric references in the collision tests.
2. Encoded input behaves as ordinary characters for both tokenizer and tree builder. Compare state transitions and tree shape across data, comment, attribute and name contexts.
3. Each encoded unit survives token boundaries intact. Exercise chunk boundaries, emitted token boundaries and text coalescing.
4. Decode Text and Comment exactly. At scalar-only exits such as attribute values, attribute names and tag names, project isolated surrogates to FFFD inside the adapter. Record attribute-value fidelity under PM 1396 and identify the receiver for remaining scalar name exits in the per-PR plan.

**Acceptance and review.** Read back literal D800, genuine FFFD and the numeric reference `&#xD800;` as [D800, FFFD, FFFD] in data state. Repeat with a low surrogate. In a Comment the reference spelling stays literal. Verify the actual strict rejection, rollback, recovery and absence of duplicate effects. Keep strict-success and decoded-network supplementary-scalar controls. Exercise all public entrances and ensure adapter encoding never appears in session data, ECS or the VM. PR 4 updates the fragment and document entry descriptions in `docs/architecture/dom.md`. Before implementation, submit the full PR 4 plan for independent review. If a property proves infeasible, return the counterexample to PM for architect disposition; a replacement parser backend is a separate decision.

### Storage decision and the rendering boundary

Web IDL specifies a sequence of units. Three physical forms can preserve it. The following costs follow from the representations; they are not benchmark results.

| Form | Unit operations | Scalar readers and ECS ownership | Decision |
|---|---|---|---|
| UTF-16 sequence | Length and indexed unit lookup are constant time. | An ASCII source requires two bytes of payload per unit and conversion to UTF-8 for each rendering pass. Caching a second payload requires invalidation. | Useful for unit-heavy workloads. Repeated scalar reads of well-formed text rule it out as the sole form here. |
| Generalized UTF-8 preserving isolated surrogates | Computing a unit offset requires decoding and a half-pair case. | Well-formed bytes can be borrowed as text after validating them or maintaining proof of validity. Mutation and concatenation need an encoding invariant across adjacent surrogate halves. | Preserves compact scalar text but introduces an encoding and validity machinery shared by every producer. |
| One DOMString with two private forms | Well-formed text uses String; data containing isolated surrogates uses UTF-16 units. Scalar-form unit offsets require a scan. | Rendering borrows the existing scalar string on the common path. The units form projects on demand. Only one payload is authoritative per value. | Selected. It preserves exact DOM observations and the scalar read path using existing Rust representations. The type owns transitions and projection. |

At 71b725fb, `git grep -n -w TextContent 71b725fb -- '*.rs' | rg '^71b725fb:crates/'` finds 211 lines across 15 crates, including writers, tests and presence checks. Layout inline collection and accessible-name computation read scalar text. All scalar consumers call one projection on DOMString; it returns borrowed or owned text and keeps no cache. DOM-facing consumers use the exact unit operations. See the units plan for the producer and consumer census.

X33 render-constructs BX-3 moves the generated-content producer from the pseudo entity to data on the originating element. At this base `crates/css/elidex-style/src/generated_content.rs:161` writes scalar text to the pseudo's TextContent. Whichever PR lands second adapts that producer at its then-current location. Neither requires the other to land first. PM coordinates the rendering crate changes with Layout and L1.

PM sends the umbrella for structural review and starts independent plan-review for each implementation PR. Recheck its plan against the landed predecessors before coding. isConnected follows separately.

## §2. Coupled invariants

- Binding conversion × code units. DOMString preserves every input unit. An offset counts those units after Web IDL conversion.
- Code units × live state. A split inside a pair moves endpoints by one code unit and records the original sequence before truncation.
- Binding conversion × live state. Receiver, arity, conversion and bounds failures cannot insert a sibling, move a boundary or enqueue a record. Side effects of user coercion precede the split.

### Range ownership at this base

The [L3 tidx plan](2026-12-tree-model-tidx-range-position-derivations.md) originated in #858 (92a1ad3d). Its §0.1 and §4.1 own Range/Selection child-to-position reads, non-CharacterData node length and child spans. §0.2 rows 2 and 4 distinguish mutation event indices from those reads. §2 CAP × LIVE and §5.2 describe how the live bridge consumes indices without walking children. §12 assigns generic wide insert/remove regression coverage separately. The uncapped predecessor fix #863 is already at this base.

For a split, DOM-Codex owns the operation producing the insert, split and replacement events and verifies the resulting live offsets. The existing LiveRangeBridge owns the endpoint writes. Keep the parent index supplied by ECS and the existing single bridge consumer. Text length comes from its code units. L3 owns derivation of child positions and lengths for tree containers. Neither slice needs a second offset writer or a dependency on tidx landing. If evidence calls for changing index population, sibling traversal rules for Range, or generic live adjustment, bring the concrete case to PM before either lane edits that contract.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 | DOMString conversion | paired and unpaired units | VM to shared character data | yes | yes |
| WHATWG DOM §4.11 | split steps 1–9 | errors, parented and detached | shared split operation | yes | yes |
| WHATWG DOM §4.10 | data access and replacement | Text and inherited CharacterData members | shared handlers | yes | yes |
| WHATWG DOM §4.11 | wholeText | contiguous Text and CDATA | existing Text prototype and DOM query | yes | yes |
| WHATWG DOM §4.12 | CDATASection interface | inherits Text | existing wrappers | yes | yes |
| WHATWG HTML §13.2.3.5 | preprocess input | strict success for scalar input or strict rejection and recovery for a literal surrogate | PR 4 fragment and document input | yes | yes |

Each linked plan defines the branch controls for its rows. Stage 2 and independent implementation review apply to each landed change.
