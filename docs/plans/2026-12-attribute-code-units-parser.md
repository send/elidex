# P — decode recovered attribute pairs before ECS insertion

Part of the [attribute program](2026-12-attribute-code-units-umbrella.md), based on [K #1003](https://github.com/send/elidex/pull/1003) at `b8ae05a2`. [V #996](https://github.com/send/elidex/pull/996) and K landed exact values and names in one ordered `Attributes` map. [Markup recovery #983](2026-12-text-characterdata-markup.md) still projects both fields at the last producer, `elidex-html-parser/src/convert.rs::build_element_data`. P changes that boundary without a new public API.

### Before changing the producer

Run the new expectations on this base first. In `tests_markup.rs::projected_names_compare_after_tree_construction`, the fixture helper maps @ to D800. With `<i a@=1 a�=2 title='@'>`, the base returns one projected a-name with value 1 and a replacement character in title. Assert three ordered entries with exact units, including D800 in title. Repeat with the two a-names reversed and with a single isolated unit in the value of an ordinary scalar key. The separate value case must fail even if the key comparison stops the first assertion. Confirm the same failure through a public setter. Keep the old tag, processing-instruction and SVG checks as separate controls.

## §1. Replace PM 1773's projection rule

1. Keep the strict tokenizer's original input error ordering and rollback. A strict success supplies scalar token strings to `tree_builder/insert.rs` through exact DomString construction. Preserve strict merging of attributes into existing elements. Parse errors replay the original source. DamagedTree still fails without replay. Network input stays decoded once.
2. Keep #983's escaped alphabet and complete-field decoder. The context transport introduced for V and extended in K already encodes the current fragment context in the same mode as the input. Retain the encoded representation through html5ever tokenization, duplicate detection, foreign adjustment and active formatting comparisons. Do not decode at token emission or replace an unpaired unit while building a synthetic context.
3. In `elidex-html-parser/src/convert.rs::build_element_data`, for each surviving RcDom attribute in order, decode the complete local name and complete value separately to DomString via the `text` method from `transport.rs`. Pass the exact pair to the ordered `Attributes` component. Delete `spellings`, the projected qualified-name hash and the first-spelling skip together. Keep scalar projection for element tag names and doctype fields. Preserve derived component initialization, nested template content and declarative shadow handling. Check recognized shadow configuration against exact ASCII tokens.
4. Preserve the current namespace drop at the final local-name insertion. An adjusted XLink href and an unqualified href still share one local key. This defect belongs to `#11-attribute-namespace-model`. No prefix synthesis or second duplicate detector. Preserve script-created literal colon names under K's existing rule. Slot completion covers exact code units of the represented fields.

### Implementation boundaries at K

- In `convert.rs:237–255`, replace the entire per-element spelling table and projected insertion with `attributes.set(transport.text(attr.name.local.as_str()), transport.text(&attr.value))` for each surviving pair. Keep `transport.project` for the tag and doctype. Preserve the scalar fast path of `transport.text`. The strict backend already calls `attributes.set` with scalar slices in `tree_builder/insert.rs`. No second lookup, parser-specific cache or post-insertion attribute setter is needed.
- Keep `lib.rs::parse_html_fragment_checked` selecting escaped mode for unpaired context keys or values, including when input is scalar. `mode.context_value` encodes both. Feed the backend one scalar at a time as well as a whole string, so the marker and payload straddle calls. Compare each result with independently constructed unit vectors. Comparing the two trees alone could hide a common projection. Test the last unit of one field and the first of the next as separate high and low surrogates, and a genuine pair inside one field.
- In `element_init.rs::attach_derived`, remove the stale comment that both producers supply scalar values. Test an iframe with exact `srcdoc` and a scalar keyword control. Check the existing declarative shadow test path with a valid mode and an unpaired near miss.
- Put the VM regression suite in a new `tests_dom_parser/attribute_units.rs` child using the parent's `bound_vm` and `assert_true`. The parent `tests_dom_parser.rs` is 987 lines at this base. Leave the existing Text and Comment test intact. Use `tests_markup.rs` for parser fixtures and the script-session tests in `mutation/html_fragment.rs` for queued markup. Exercise `Mutation::InsertAdjacentHtml` through queue flush as well as the existing `apply_insert_adjacent_html` test. Keep scalar-only fixture helpers in `convert.rs` out of exact assertions.

#### Creation-time is value and definition matching

1. [HTML §13.2.6.1, create an element for a token, step 14](https://html.spec.whatwg.org/multipage/parsing.html#create-an-element-for-the-token) takes `is` from the token attributes, or null when absent. The [DOM §4.9 element is value](https://dom.spec.whatwg.org/#concept-element-is-value) is initialized at creation, independently of later content attribute edits. Pass the exact optional value from `attach_derived` through `derive_created_element_components` in `created_element.rs` to `state.rs`. Store `Option<DomString>` in the existing `CustomElementState.is_value`. Keep absence, empty and unpaired values distinct. No new component or registry representation is needed.
2. Apply [DOM §4.9, create an element, step 6.3](https://dom.spec.whatwg.org/#concept-create-element) using the original non-null test even when scalar definition lookup finds no match. Without a definition, an HTML button with a non-null creation value still gets `Undefined` state. Keep the built-in candidate exact until lookup. An unpaired candidate cannot match a scalar registry key. Never substitute FFFD, use a sentinel name or drop the state on lookup failure. Autonomous elements still match by local name. Preserve the existing rules for clearing the slot on autonomous upgrade.
3. Parse buttons with `is` equal to x- followed by literal D800 and by genuine FFFD. Before registration assert `Undefined` and the exact stored units for each. Separately check with a matching scalar built-in definition for the FFFD spelling in the existing registry. Only the scalar candidate may match. Include absent and empty controls. Exercise the registry directly where the VM does not expose customized built-ins.
4. On fresh unregistered instances, change the content attribute and verify only the current attribute is emitted. Remove it, then call `cloneNode(false)`. [DOM §4.4, clone a single node, step 2.4](https://dom.spec.whatwg.org/#clone-a-single-node) passes the original creation value through `node_methods/clone.rs::propagate_ce_identity`. Assert both attribute lists lack `is` and both states retain the original units. Under [HTML §13.3, serializing HTML fragments](https://html.spec.whatwg.org/multipage/parsing.html#serialising-html-fragments), `element/markup.rs` must emit the saved non-null value exactly once when the attribute is absent. Escape its original units in attribute mode. Compare original and clone `outerHTML` as UTF-16, including D800 versus FFFD, empty versus absent, and a quote or ampersand. A later-added and removed `is` on a button created without one must leave no synthetic attribute.

### Collision oracle

Square brackets denote a single literal input unit. The output is the attribute list in insertion order before serializer sorting.

| Input attributes on one element | Expected after P | Authority |
|---|---|---|
| `a[D800]=1 a[FFFD]=2` | Both entries in that order, values 1 and 2 | Distinct names, PM 1773 workaround retired |
| `a[FFFD]=1 a[DC00]=2 a[D800]=3` | Three distinct entries in order | No scalar comparison |
| `A[D800]=1 a[D800]=2 b=3` | `a[D800]=1`, then `b=3` | HTML §13.2.5.33 folds ASCII and removes the later exact duplicate |
| `a=1 A=2` with a separate unpaired value | One a with value 1 | Ordinary duplicate in escaped replay |
| SVG a with `href=1 xlink:href=2` or reverse | One local href with 2 or 1 respectively | Existing namespace defect, independent of UTF-16 |
| Script updates existing `a[D800]` | Latest value, unchanged position, stable Attr | DOM mutation after parsing |

## §2. Coupled invariants

A = tokenizer and tree-builder equality. B = decoded attribute identity. C = context, mode and downstream effects.

- A × B. Keep distinct encoded names apart until each completed field has been decoded. True token duplicates have already been discarded. Different namespaces may still collapse at local insertion.
- A × C. The synthetic context and source share one alphabet. Current MathML encoding controls the integration point on each setter call, including when only a context attribute forces escaped mode.
- B × C. Compare the recovered list through exact getters, Attr, enumeration, clone and serialization. Parser construction emits no script-side attribute mutations. Replacing children and subsequent script edits produce their own effects once.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| HTML §13.2.3.5 Preprocessing the input stream | input errors | surrogate, control, scalar | strict cursor and replay | yes | yes |
| HTML §13.2.5.33 Attribute name state | name completion | fold, exact duplicate, distinct | tokenizer and build_element_data | yes | yes |
| HTML §13.2.5.36 Attribute value (double-quoted) state | double quoted value | literal or reference | recovery | yes | yes |
| HTML §13.2.5.37 Attribute value (single-quoted) state | single quoted value | literal or reference | recovery | yes | yes |
| HTML §13.2.5.38 Attribute value (unquoted) state | unquoted value | delimiter or data | recovery | yes | yes |
| HTML §13.2.5.84 Numeric character reference end state | numeric reference | surrogate, marker, payload | transport tests | yes | yes |
| HTML §13.2.6.5 The rules for parsing tokens in foreign content | foreign content | adjusted attributes and integration | conversion | no | yes |
| HTML §13.4 Parsing HTML fragments | fragment context | current attributes and mode | parse_html_fragment_checked | yes | yes |
| HTML §13.3 Serializing HTML fragments | serialize | stable keys and escaped values | markup.rs | yes | yes |
| DOM §4.9 Interface Element | subsequent mutation | exact match and sibling | setters | yes | yes |
| DOM §4.9.1 Interface NamedNodeMap | list view | order, identity, retrieval | NamedNodeMap | no | yes |

## §4. Acceptance and close

Invert only the obsolete projected attribute expectations in the #983 fixtures. Keep Text, Comment, tag comparison, doctype and namespace controls. Execute the collision table in a div fragment and the independent progressive document parser, inspecting both ECS pairs and public markup receivers where available. Use separate fixtures for HTML and SVG, with a literal isolated text unit to force SVG replay. Check an ordinary strict parse and scalar fallback containing a literal U+0080 beside a private-use payload.

Test each quote mode with D800, DC00, FFFD, numeric references for surrogate values, U+0080, its numeric reference, literal and referenced U+E000 and U+E800, and a valid supplementary pair. Literal isolated units survive, surrogate references become FFFD and the numeric reference for 0x80 becomes U+20AC. Split feeds inside escapes and between fields. Compare order, names and values as exact units on document and fragment trees, including formatting reconstruction and template contents.

On a MathML annotation-xml target set an unpaired context attribute and use scalar malformed markup containing literal U+0080 followed by U+E000. Compare against an ordinary scalar recovery. Toggle encoding between text/html, application/xhtml+xml with mixed case, an unpaired near miss and absence. Check namespaces and exact attributes of the new children after each actual setter. Repeat with unpaired source and ordinary context. Assert encoded data reaches neither script nor diagnostics.

For a recovered event handler value, verify exact pending and readback units through V's handler path. At `b8ae05a2`, `event_handler_attrs.rs::event_handler_source_for_vm` still projects at the compiler boundary. Inspect pending source before that conversion. Leave X37 compiler input to its owner. Run Element and ShadowRoot setters, outerHTML, queued adjacent insertion and inert DOMParser. Check the retained Attr of one recovered spelling while modifying and removing its sibling. Verify order before serialization and compare by name after reparsing safely serializable fixtures. Observe a single child replacement without synthetic attribute notifications from parser construction. Then update H and remove R, asserting exact names and old values in order and stable H identity. Here H and R are a followed by D800 and FFFD respectively. Exercise strict rollback after a valid prefix. Update the DOM and core architecture contracts and cite the new tests at landing. Request closure of `#11-dom-text-code-unit-fidelity` only once V, K and P acceptance passes. The namespace and DOMParser full-document slots stay open.
