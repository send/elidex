# S — group the ECS attribute constructor and resolver

Part of the [attribute program](2026-12-attribute-code-units-umbrella.md). Standalone behavior-preserving prerequisite at `799f0c30`. `wc -l crates/core/elidex-ecs/src/dom/mod.rs` reports 1001 lines. V must change the initial Attr value and K must change its local name and name resolution. Both operations belong with the existing attribute accessors.

## §1. Change boundary

Move the inherent `EcsDom` methods `create_attribute` and `resolve_attribute_qname` with their documentation from `dom/mod.rs` into `dom/attribute.rs` inside elidex-ecs. Carry across the precise imports for `Cow`, `NewNodeOwner` and constructor inputs where used. Remove only imports made unused. Keep signatures, visibility, helper calls and tests unchanged. Check that links to the resolver still resolve. Do not change unrelated node factories or move public types between modules.

## §2. Coupled invariants

A = stable public path. B = same entity and owner. C = same resolver behavior.

- A × B. Existing callers create the same NodeKind and owner through the existing inherent method.
- A × C. All callers use the same entry, including qualified-name lookup and wrapper cache resolution.
- B × C. Construction keeps the provided name verbatim. Name-based lookup remains responsible for its own HTML case rule. No extra folding on attach.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| DOM §4.5 Interface Document | createAttribute | owner and empty initial value | create_attribute | yes | yes |
| DOM §4.9 Interface Element | get an attribute by name | HTML lowercase versus foreign case | resolve_attribute_qname | yes | yes |
| DOM §4.9.2 Interface Attr | Attr owner | detached at creation | AttrData initialization | yes | yes |

## §4. Verification

Compare the moved bodies against the parent revision excluding module indentation. Verify HTML mixed-case lookup, SVG viewBox, MathML, non-element and borrowed-input lifetime via `dom/tests/namespace.rs`. Run ECS and DOM API tests including Attr creation and owner document. Confirm workspace compilation and rustdoc. Reject a change to behavior or storage in S. Proceed to V only after S lands.
