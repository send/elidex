# Preserve script markup code units during HTML recovery

## §1. Producer and parser boundary

PR 4 owns the markup-ingress facet of `#11-dom-text-code-unit-fidelity` (PM 1631). On #965's tree the shared projection is `element/markup.rs::parser_markup_input`. Its callers include both the direct DOM handlers and the VM paths in `dom_inner_html.rs` and `dom_parser.rs`. Pass the exact DOMString through direct and queued fragment insertion and document parsing. Network decoding continues to supply scalar input. Preserve the fragment context, insertion position and parser options across strict rejection and recovery.

## §2. Recovery transport decision

The recovery backend pinned by Cargo.lock is html5ever 0.40.1. Both fragment and document entry points in elidex-html-parser/src/lib.rs use its scalar input and RcDom output. An isolated input surrogate must remain distinguishable from a genuine replacement character and from character-reference output. The umbrella requires each encoded unit to survive token boundaries intact.

Two candidate transports fail different controls:

- **One reserved scalar per surrogate.** If D800 maps to E000, a numeric reference to E000 produces the same scalar in data state. Escaping literal E000 in the source does not escape the tokenizer's output. Choosing markers absent from this document also needs a total fallback: a comment can contain every private-use scalar alongside all 2,048 isolated surrogate values (separate adjacent units with spaces).
- **A prefix followed by a payload scalar.** In html5ever's ScriptDataEscapedDash state the ordinary-character branch consumes one character and emits it immediately before changing state (tokenizer/mod.rs, state beginning at line 1352). A two-character encoding starting in that state can therefore put the prefix at the end of a character token and the payload in the next one, even if supplied in one input chunk. Buffering only across input chunks does not meet the token-boundary condition.

PM/architect decision requested before implementation: may the adapter reassemble such units before forwarding character tokens to the tree builder, with an explicit contract for every intervening non-character token, or must the tokenizer itself preserve input provenance? Either choice must demonstrate collision freedom at numeric references and preserve tokenizer and tree-builder decisions. The supported inputs include adversarially dense scalar alphabets. These counterexamples concern the two candidates above.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §3.2.10 | DOMString conversion | scalar, isolated high or low surrogate | script and direct markup entry | yes | yes |
| HTML §13.2.3.5 | preprocess input | strict acceptance or rejection and full replay | strict and recovery dispatch | yes | yes |
| HTML §13.2.5 | tokenize | data, comment, raw text, character reference, names and attributes | html5ever adapter | yes | yes |
| HTML §13.2.6 | construct tree | fragment context, document, text coalescing and order | recovery tree conversion | yes | yes |

## §4. Acceptance before landing

1. For Element and ShadowRoot innerHTML and setHTMLUnsafe, outerHTML, DOMParser(text/html), and direct and queued insertAdjacentHTML, read Text and Comment back as UTF-16 units. Distinguish literal D800, FFFD and the reference spelling for D800 (data-state outputs D800, FFFD, FFFD); repeat for DC00. The spelling stays literal in a comment.
2. Exercise names and attribute values at the scalar exit, including the chosen marker alphabet. Project isolated units there once. Attribute fidelity remains with PM 1396. Confirm neither encoding nor decoder state reaches session data, ECS or script.
3. Force strict rejection after a valid prefix. Verify the partial tree is discarded, recovered nodes appear once in order, and queued insertion and observable effects run once. Cover ordinary strict-success and supplementary network input.
4. Demonstrate all four PM 1631 transport properties with the selected design, including split input chunks, emitted token boundaries and characters synthesized by numeric references. Update the document and fragment parser contracts in docs/architecture/dom.md. Independent plan review precedes implementation.
