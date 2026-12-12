# Exact attribute names and values in the ECS DOM

Structural review draft at `799f0c30`. DOM-Codex owns the remaining attribute facet of `#11-dom-text-code-unit-fidelity` under PM 1396 and PM 1773. [Text and CharacterData](2026-12-text-characterdata-umbrella.md) established one engine-independent DOMString, and [markup recovery](2026-12-text-characterdata-markup.md) delivers exact Text and Comment. An attribute still loses units even on a direct write. The observable distinction is between a lone D800, a lone DC00 and a genuine FFFD. Length alone cannot distinguish them.

## §1. Deliverables, ownership and order

The experiment is whether the element's single ordered `Attributes` component can remain authoritative for its attribute list and current values across exact script reads, parser insertion, synchronous effects and scalar consumers. This continues the current DOM conformance work before the agent-scoped World transition. It uses the existing World, lifetime rules and phase ownership. It requires neither B1 nor a new interface installer. EventTarget construction stays on the separate X05 path after R-NAT.

| Order | Independently reviewable outcome | Merge prerequisite |
|---|---|---|
| [S — extract attribute operations](2026-12-attribute-code-units-split.md) | Move the owner-aware constructor and name resolver out of the oversized ECS module with identical behavior. | #983 |
| [V — values](2026-12-attribute-code-units-values.md) | Exact value for each existing scalar key across write, read, copy, serialization, derived equality and change delivery. | S |
| [K — keys](2026-12-attribute-code-units-keys.md) | Distinct names survive name-based operations, enumeration, identity and filtering. | V |
| [P — parser producer](2026-12-attribute-code-units-parser.md) | Recovered attributes and fragment context use both exact dimensions. Remove the projection workaround. | K |

Obtain PM structural approval before independent plan review. Review each slice against its then-current base before implementation. Record its reviewed plan SHA in its implementation PR. S is a standalone prerequisite. V and K each replace one coordinate throughout the engine in one change. P switches the remaining scalar-only producer once its destination can represent the result. The slot stays open until P passes the cross-entry controls below. No temporary map, dual write, optional migration flag or alternative getter. If another lane changes the namespace model first, reconcile the shared key design with PM before K.

### Inventory at the base

Run from the clean base with `rg -l 'get_attribute\(|with_attribute\(|set_attribute\(|remove_attribute\(|\bAttributes\b' crates -g '*.rs'`. The file count with `wc -l` was 426. Grouping by `cut -d/ -f3 | sort -u | wc -l` gave 26 crate directories. This is a search population including tests, comments and unrelated uses. It misses consumers reached only through record fields and VM strings. Repeat on the implementation base and audit the following additional paths.

| Boundary | Evidence at the base and destination |
|---|---|
| ECS storage | `elidex-ecs/src/components.rs` has `Attributes.map: IndexMap<String, String>`, `AttrData` and `AttrEntityCache.entries`. Replace the attribute use of `impl_string_map!`. Keep unrelated scalar maps intact. The element owns ordering and current values. Materialized Attr nodes follow the existing cache lifecycle. |
| Mutations | `dom/attribute.rs` captures `AttributeWrite.old_value`, synchronizes cached Attr, advances versions and dispatches `MutationEvent::AttributeChange`. Include non-dispatching reconciliation and removal. `dom/slot/projection.rs` uses a string-keyed first-slot index. |
| Session and callbacks | `elidex-script-session/src/mutation/mod.rs` has scalar queued fields, name and record construction even though record old_value already accepts DomString. Follow `attribute_filter` in elidex-api-observers and the VM, and `observed_attributes` through elidex-custom-elements registration, upgrade, consumer and reaction delivery. |
| Entry and identity | `elidex-dom-api/src/util.rs` projects in `require_string_arg`. Use `require_dom_string_arg`. Audit `element/{props,attrs,tree}.rs`, `char_data/attr.rs`, `class_list.rs`, `live_collection/mod.rs`, VM `element_attrs.rs`, `attr_proto.rs`, `named_node_map.rs`, `dataset.rs` and reflected setters. VM string IDs remain per VM. |
| Producers and exits | Strict `tree_builder/insert.rs` supplies scalar token fields. Recovery `convert.rs::build_element_data` projects both fields. `element/markup.rs` sorts and escapes scalar pairs. Wasm `host/funcs.rs` exposes UTF-8. Style, layout, forms, event handlers, URLs, accessibility and rendering must classify each read by its consuming algorithm. |

Before changing either coordinate, inventory callers via `rg -n 'AttrData|AttrEntityCache|AttributeWrite|AttributeChange|attribute_record|attribute_filter|observed_attributes|attr_get\(|attr_set\(|get_utf8\(|to_scalar\(' crates` plus the type-checker after substitution. Record the sink decision with the implementation review. A scalar projection is allowed at a specified scalar conversion or an explicitly documented engine boundary such as the UTF-8 Wasm ABI. A projected result cannot be used to recover a key, make a DOMString equality decision or write the source attribute back. Check touched file lengths again. Split cohesive units over 1000 lines separately before edits.

### Fragment context between landings

As soon as the component can contain unpaired values (V), the fragment context is a second input to the recovery adapter. V selects one transport mode from source and context values and applies it to every input field. K extends the decision to keys. P removes the projected output step. This ordering keeps every intermediate context readable while leaving one producer to switch at the final boundary.

## §2. Coupled invariants and boundaries

A = exact ordered pairs in one ECS component. B = live Attr identity and ordered effects. C = conversion at parser, VM and scalar boundaries.

- A × B. Change only the exact key, keep list position on update and capture the previous units before mutation. Detach freezes that value. An equal-value write retains specified effects.
- A × C. Normalize ASCII only where required, keep valid pairs intact, and never compare projected keys. Decode complete recovered fields after tree construction.
- B × C. Wrapper keys, observer filters and custom-element observations use the same names as the operation. Missing, empty and a single isolated unit have separate tests.

| Case | This program | Remaining owner |
|---|---|---|
| `a[D800]`, `a[DC00]` and `a[FFFD]` with the same namespace | Keep three names, values and positions. K covers direct writes, P covers parser input. | Close this facet after P |
| Duplicate attribute on one token after ASCII folding | Keep the tokenizer's first exact occurrence. Updating an existing attribute by script writes the latest value in place. | Covered |
| SVG `href` and `xlink:href` adjusted to the same local name | Keep the existing local-only last write in either order. This is a known defect for distinct namespaces. | `#11-attribute-namespace-model` |
| Namespace URI, prefix, namespace-aware create/get/set/remove, qualified versus local lookup, namespace-aware serialization and callback applicability | Preserve current support and limitations. No new NS API or guessed splitting at a colon. | `#11-attribute-namespace-model`. Observer namespace reporting also tracks `#11-mutation-observer-extras` |
| Element names, doctype fields, PI node kinds and full-document DOMParser behavior | Keep #983's scalar exits and parser route. | Outside attribute fidelity. PI and document routes stay with `#11-html-processing-instruction-states` and `#11-domparser-full-document-parse-fidelity` |

PM 1773's first-spelling rule protects scalar storage after projection. Retire it only in P. Distinct names then occupy distinct entries. An exact duplicate was already handled by the tokenizer. A different namespace with the same local name still collides at the existing local-only insertion step. No collision is resolved by comparing lossy strings.

### Alternatives and adjacent programs

A replacement-character map destroys identity. An entity-keyed table for exceptional inputs would duplicate clone, teardown, mutation and reconciliation rules. A VM pool handle on an element would bind ECS state to one runtime. The canonical `DomString` representation in elidex-plugin already covers both scalar and unpaired storage. Reuse it. Preserve the ScriptSession operation boundary in [chapter 13](../design/ja/13-script-session.md), the [parser tiers](../design/ja/11-parser-design.md), [DOM architecture](../architecture/dom.md) and [B1 ownership](2026-06-agent-scoped-ecsdom-world.md). Slot projection, custom-element reactions and existing form reconciliation keep their owners and scheduling. Coordinate changes to their algorithms beyond exact transport with PM.

### Contracts with VM P4 and L3

**Handler source (V → final X37 PR).** Both inline script and event handler content attributes feed VM source. V carries the handler value as `DomString` through pending listener state and reconciliation to the VM compiler boundary. There, `event_handler_source_for_vm` (NEW) is the sole named, lossy handler conversion alongside `ResolvedScript::source_for_vm` in `elidex-navigation/src/loader.rs` for inline scripts. Mark both exits with their receiver, VM P4's `#11-vm-source-text-code-points`. X37's final PR removes both conversions when the VM accepts exact source. Keep the existing string types. Neither registration nor reading back an attribute may use the compiler's scalar copy.

**Attr identity.** The ECS path uses `AttrData` and `AttrEntityCache` to materialize entities. The VM path uses `AttrState` in `vm/host/attr_proto.rs` with owner, qualified name StringId and optional detached value StringId. V makes values exact in both models in the same PR. K does the same for keys. Sharing a snapshot conversion adds no identity state and leaves both lifetimes intact. L3 owns their eventual unification under `#11-dom-api-attr-entity-model-unification`, including the separate cross-element in-use and Attr clone questions. Tests here clone an element's attribute list.

**Namespace handoff.** Combining namespaces and exact names would change the key type once and share the downstream update of mutation records, filters and wrappers. We decline that option because it couples independent questions of spelling and namespace identity, extends this work to namespace-specific lookup and dispatch, and would pull L3's program into the critical path. If K lands first, L3 inherits exact unit equality and hashing for name components and must keep projection out of comparisons. K leaves the namespace and prefix coordinates, local versus qualified name distinction and their lookup rules to `#11-attribute-namespace-model`. If L3 lands first, K preserves those coordinates and applies exact spelling to the resulting representation after coordination with PM. Neither direction requires the other program to land first.

Before implementing V or K, notify PM of the current caller inventory and shared files so that PM can schedule the migration with Layout, L3, L1 and VM P4. The search counts are candidates, not a prediction of edits.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 DOMString | DOMString conversion | scalar, pair, isolated unit | V and K bindings | yes | yes |
| DOM §4.9 Interface Element | attribute list | insertion, update, removal | V and K ECS writes | yes | yes |
| DOM §4.3.2 Queuing a mutation record | queue record | filter and old value | V and K observers | yes | yes |
| HTML §8.1.8.1 Event handlers | handler source | pending, suppressed, compiled | V listener and VM boundary | yes | yes |
| HTML §13.2.5.33 Attribute name state | compare token names | exact duplicate versus projected collision | P recovery | yes | yes |
| HTML §13.3 Serializing HTML fragments | attribute output | stable ordering and escape | V and K serializer | yes | yes |

## §4. Exit

Run direct engine-independent and public VM tests with the same unit vectors and compare actual units, identity, order and effects. Include supported scalar regressions and both namespace collision orders. Run affected-crate tests, clippy, the plan preflight, local CI and independent implementation gates per slice. Publish the final exact and scalar contracts in docs/architecture/dom.md and docs/architecture/core.md. Record the namespace limitation alongside the passing controls. No new namespace or interface coverage is claimed.
