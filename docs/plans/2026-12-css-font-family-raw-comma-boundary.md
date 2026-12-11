# Preserve family names across raw CSS comma boundaries

**Slot**: #11-css-font-family-raw-comma-boundary (PM 1634, L1). Base: #940, `0934c32e`.

## §1. Reproduction and reachability

Given a font-family winner carrying raw CSS `"A,B", serif`, the computed
family list should be `["A,B", "serif"]`. At the base,
`parse_font_family_from_raw` splits inside the string and returns three
fragments. An escaped identifier comma has the same boundary problem.
A malformed internal value consisting of one quote can also panic when the
helper slices between two supposed quotes that are actually the same byte.

In `crates/css/elidex-style/src/resolve/font.rs`, the winner dispatch sends
both RawTokens and a top-level String to this helper. A String *inside* a
typed List is already a decoded name and is copied once. A Keyword is one
name. The missing-winner branch inherits the parent's vector. Preserve these
distinct contracts, including the interpretation of a top-level String by
this specific resolver.

The builtin longhand and font shorthand normally produce a List. The text
handler also parses a family list into typed items. Pending var() winners
are expanded and reparsed with the admitting registry. A passing stylesheet
example alone therefore cannot demonstrate that the raw path was fixed.
During implementation, trace the winner variant for the direct and substituted
stylesheet controls. Record any confirmed authored route to raw storage, or
report that the failure reproduced only at the raw-winner boundary. Update
the raw helper's comment, which currently attributes this branch to var().

## §2. Implementation

Use the component traversal landed in `crates/css/elidex-css/src/comma_list.rs`
to visit complete outer items. Retain the raw resolver's existing unbounded
item count, item order and omission of tokenless segments. The animation limit and
the registered text handler's authored limits belong to their own callers.
Avoid allocating one String or option per empty item for comma-only input:
factor the existing traversal into a visitor if necessary; keep
`map_comma_list` as its collecting adapter, with the existing public API,
zero-cap behavior and cap counted in input segments. One scanner serves both.

Put the shared single-family reader in elidex-css and export it for
elidex-css-text and elidex-style, which already depend on that crate.
Use cssparser to return a typed String for one quoted token (including
the empty string), or a typed Keyword for consecutive identifiers joined
with single spaces. Preserve decoded case, escapes and quoted whitespace.
The reader takes the caller's identifier-word limit and leaves the next
token unconsumed when the limit is reached.

| Caller | Contract retained at the call site |
|---|---|
| Builtin font shorthand and font-family longhand in `crates/css/elidex-css/src/declaration/font.rs` | Replace both copies of item parsing. Both can use the existing List-producing list loop. Preserve rollback on failed item, declaration exhaustion, empty-list failure and existing uncapped item/word counts. |
| Registered text handler in `crates/css/elidex-css-text/src/lib.rs` | Use the reader with the existing 32-word limit and keep its 256-family list limit. Preserve current success/error and remaining input at the limit. |
| RawTokens and top-level String in elidex-style | Parse the whole bounded item with no word cap. Omit tokenless segments (including comment-only segments). Keep a decoded empty string as one family. On failure retain the trimmed source of the internal item as one opaque entry. This recovery belongs only to the raw converter. |

For example, a lone opening quote at EOF produces an empty string token
and therefore one empty family. The empty source yields an empty vector.
Keep the current authored grammar coverage: ordinary custom names and
generic keywords are covered. Full reserved-word validation and functional
generics such as `generic(fangsong)` already fall outside that implementation.
The latter is valid CSS Fonts syntax; retaining its spelling in raw storage
does not establish support for evaluating it. No new grammar work is assigned.

The change ends at the computed family vector. Font selection, HTML font
face attributes, public String handling in the separate text handler, and
validation of unrelated authored declarations retain their own contracts.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS SYNTAX 3 §4.3.1 Consume a token | Dispatch on input | Single/double quote vs outer comma | cssparser tokenizer | partial | yes |
| CSS SYNTAX 3 §4.3.2 Consume comments | Skip comment | Embedded comma or comment-only segment | tokenizer → raw converter | ✓ | yes |
| CSS SYNTAX 3 §4.3.5 Consume a string token | Finish or decode | Closing quote or EOF returns accumulated text, including empty; escaped quote decodes; bare newline produces bad-string | tokenizer → family reader | partial | yes |
| CSS SYNTAX 3 §4.3.7 Consume an escaped code point | Decode escape | Ordinary escaped comma/space, hex digits with optional terminator | tokenizer | partial | yes |
| CSS SYNTAX 3 §4.3.12 Consume an ident sequence | Accumulate identifier | Escaped delimiter remains name data | tokenizer → family reader | partial | yes |
| CSS SYNTAX 3 §5.5.8 Consume a component value | Group nested content | Function or simple block enclosing a comma | shared CSS traversal | partial | yes |
| CSS SYNTAX 3 §5.4.10 Parse a comma-separated list of component values | Steps 3–4 | Stop at comma-token or EOF, discard separator, return groups | shared traversal → raw winner (empty-final delivery is local policy) | ✓ | yes |
| CSS FONTS 4 §2.1 Font family: the font-family property | Retain fallback order | Supported named families and generic keywords | resolve_font_family → computed vector | partial | yes |
| CSS FONTS 4 §2.1.1 Syntax of <font-family-name> | Read a family | String or custom-ident sequence joined with one space; reserved-word restrictions are not expanded here | shared family reader | partial | yes |
| CSS FONTS 4 §2.1.2 Syntax of <generic-font-family> | Recognize generic form | Existing generic keyword behavior; functional generics are outside the guarantee | declaration callers | partial | yes |

**Breadth**: K=2, M=10. **Split decision**: one PR. The shared boundary exists
and the observable change is confined to one raw-property consumer.

### §3.1 User-input touch audit

Strings, CSS escapes, comments, arbitrary delimiters and malformed or empty
items can reach the converter. Keep original slices until token decoding
finishes (an escaped trailing space is data). Preserve typed list entries
byte-for-byte, including a decoded name containing a comma. The raw fallback
defines compatibility for internal values; it does not admit invalid authored
declarations.

## §4. Acceptance and verification

1. First add a red test using real PropertyMap winners and
   `build_computed_style` in `crates/css/elidex-style/src/resolve/font_tests.rs`.
   For both RawTokens and top-level String verify the entire result for a
   quoted comma followed by serif; repeat with single quotes and an escaped
   comma in an identifier. Include a comma in the final family to catch
   truncation at EOF. Use an explicit parent vector to distinguish inheritance.
2. Cover quoted interior spaces, escaped quote and trailing space, comments
   containing commas, unquoted multi-word names, adjacent/leading/trailing
   separators, empty input, a lone quote and a malformed nested item followed
   by a valid family. Assert concrete vectors and the existing mixed-quote
   expectations. Verify more than 1024 simple names survive. If the scanner
   adapter changes, retain #940's raw slice, empty segment and cap controls.
3. Check the typed List, Keyword and inherited branches alongside the raw
   dispatch. With literal and var() stylesheet inputs containing the same
   quoted comma, assert the expected computed vector independently on both
   paths. Equality of two results alone could hide a shared error.
4. Pin `"", serif` to `["", "serif"]` for both raw variants and a typed
   List containing String("") and Keyword("serif"). For each raw variant,
   a lone quote yields `[""]`, while `A, /*,*/, serif` yields `["A", "serif"]`.
   Use the same malformed input `f(g(a,b)), serif` at three boundaries:
   raw produces `["f(g(a,b))", "serif"]`; a later invalid literal leaves
   the child's earlier valid `Child` family; a winning var() expanding to
   that input yields the inherited `Parent` family. Assert entire vectors.
5. Check the typed family member of builtin longhand and font shorthand for
   the same quoted comma, empty string and multi-word identifier sequence.
   Call the text handler directly to exercise its parser even when the
   builtin has registry precedence. Compare typed entries, parse outcome and
   cursor exhaustion against the base at 31/32/33 words and 255/256/257
   families. Keep matching controls for builtin uncapped parsing.
6. After plan approval and a Cargo slot, record red on the base and green at
   the fix, run affected crate tests and all-targets/all-features Clippy,
   then submit for independent gate review. Stage 2 uses a scheduled slot.
