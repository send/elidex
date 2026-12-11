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
item count, item order and omission of empty items. The animation limit and
the registered text handler's authored limits belong to their own callers.
Avoid allocating one String or option per empty item for comma-only input:
factor the existing traversal into a visitor if necessary; keep
`map_comma_list` as its collecting adapter, with the existing public API,
zero-cap behavior and cap counted in input segments. One scanner serves both.

For each bounded raw slice consume a complete quoted-string token or a
sequence of identifier tokens using cssparser. Decode CSS escapes, preserve
case and quoted interior spaces, and join decoded identifier words with one
space. Reuse the family-item conversion in the builtin CSS parsing layer
where the grammar matches, keeping authored whole-declaration validation
and internal recovery at their respective callers. Avoid reparsing a whole
declaration per item. Match generic families as names in the existing
computed vector. For malformed internal items keep a nonempty trimmed
literal as one entry, including nested punctuation. Empty segments, comments
alone and decoded empty names yield no entry. Quote handling must be total
even for a one-byte input. CSS EOF recovery may yield a completed string
token; consume its decoded value if it is the complete item.

The change ends at the computed family vector. Font selection, HTML font
face attributes, public String handling in the separate text handler, and
validation of unrelated authored declarations retain their own contracts.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS SYNTAX 3 §5.4.10 Parse a comma-separated list of component values | Identify outer items | Quoted/escaped comma, comment, function, outer separator and EOF | shared CSS traversal → raw winner | ✓ | yes |
| CSS FONTS 4 §2.1 Font family: the font-family property | Retain fallback order | Named and generic families | resolve_font_family → computed vector | ✓ | yes |
| CSS FONTS 4 §2.1.1 Syntax of <font-family-name> | Read family name | One string or sequence of identifiers | bounded family-item reader | ✓ | yes |

**Breadth**: K=2, M=3. **Split decision**: one PR. The shared boundary exists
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
4. After plan approval and a Cargo slot, record red on the base and green at
   the fix, run affected crate tests and all-targets/all-features Clippy,
   then submit for independent gate review. Stage 2 uses a scheduled slot.
