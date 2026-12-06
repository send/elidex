# Text and CharacterData binding conformance

Draft for structural review at base 71b725fb. PM 1518 / 1524 assigned the findings in #11-text-characterdata-binding-conformance. The observable failure motivating the storage change is splitting one supplementary character in half. Each result has length one today, but reading either unit returns FFFD. A length assertion alone cannot detect the defect.

## §1. Deliverables and review order

| PR | Observable result | Dependency |
|---|---|---|
| [Character data as code units](2026-12-text-characterdata-units.md) | Data, substring, replacement and saved old values survive a round trip with isolated surrogates. | First. Establish the ECS and script value contract. |
| [Split operation](2026-12-text-characterdata-split.md) | Required argument, exception identity, two exact halves and ordered updates agree through script and the shared operation. | Code-unit PR landed. |
| [Text interface](2026-12-text-characterdata-interface.md) | Window exposes both interface objects, CDATA inherits CharacterData, and wholeText concatenates adjacent Text data without losing units. | Code-unit PR landed. Schedule after split for the full public acceptance test. |

PM sends the umbrella for structural review and starts independent plan-review for each implementation PR. Recheck its plan against the landed predecessors before coding. Close the slot after all three pass their public controls. isConnected follows separately.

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
| WHATWG DOM §4.11 | constructor and wholeText | optional data, contiguous Text | Window and text query | yes | yes |
| WHATWG DOM §4.12 | CDATASection interface | inherits Text | Window and wrappers | yes | yes |

Each linked plan defines the branch controls for its rows. Stage 2 and independent implementation review apply to each landed change.
