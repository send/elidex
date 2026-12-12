# P — decode recovered attribute pairs before ECS insertion

Part of the [attribute program](2026-12-attribute-code-units-umbrella.md), after K. This completes the parser producer left by [#983](2026-12-text-characterdata-markup.md). At `799f0c30`, `build_element_data` applies the `project` method from `transport.rs` to attribute names and values. The old acceptance test in `tests_markup.rs::projected_names_compare_after_tree_construction` explicitly expects a single projected name for distinct D800 and FFFD spellings.

## §1. Replace PM 1773's projection rule

1. Keep the strict tokenizer's original input error ordering and rollback. A strict success supplies scalar token strings to `tree_builder/insert.rs` through exact DomString construction. Preserve strict merging of attributes into existing elements. Parse errors replay the original source. DamagedTree still fails without replay. Network input stays decoded once.
2. Keep #983's escaped alphabet and complete-field decoder. The context transport introduced for V and extended in K already encodes the current fragment context in the same mode as the input. Retain the encoded representation through html5ever tokenization, duplicate detection, foreign adjustment and active formatting comparisons. Do not decode at token emission or replace an unpaired unit while building a synthetic context.
3. In `elidex-html-parser/src/convert.rs::build_element_data`, for each surviving RcDom attribute in order, decode the complete local name and complete value separately to DomString via the `text` method from `transport.rs`. Pass the exact pair to the ordered `Attributes` component. Delete `spellings`, the projected qualified-name hash and the first-spelling skip together. Keep scalar projection for element tag names and doctype fields. Preserve derived component initialization, nested template content and declarative shadow handling. Check recognized shadow configuration against exact ASCII tokens.
4. Preserve the current namespace drop at the final local-name insertion. An adjusted XLink href and an unqualified href still share one local key. This defect belongs to `#11-attribute-namespace-model`. No prefix synthesis or second duplicate detector. Preserve script-created literal colon names under K's existing rule. Slot completion covers exact code units of the represented fields.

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

For a recovered event handler value, verify exact pending and readback units through V's handler path. If X37 has landed, test exact VM source directly. Otherwise retain V's conversion only at the named compiler boundary. Run Element and ShadowRoot setters, outerHTML, queued adjacent insertion and inert DOMParser. Check the retained Attr of one recovered spelling while modifying and removing its sibling. Verify order before serialization and compare by name after reparsing safely serializable fixtures. Inspect exact records and one child replacement. Exercise strict rollback after a valid prefix. Update the DOM and core architecture contracts and cite the new tests at landing. Request closure of `#11-dom-text-code-unit-fidelity` only once V, K and P acceptance passes. The namespace and DOMParser full-document slots stay open.
