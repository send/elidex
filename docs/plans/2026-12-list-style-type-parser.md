# PR 0 · One parser for represented list-style-type keywords

Child plan under [the list-style umbrella](2026-12-list-style-position-and-shorthand.md) §2, #11-list-style-type-parser-triplicate. Planning parent 181d5aa3. PM 1869 places the shared image parser and D between PR 0 and PR 1. PR 0 depends on the separate Roman range fix landing on main (PM 1867).

## §1. Observable contract and parent evidence

For each of the twelve ListStyleType variants, a single identifier supplied to list-style-type or to today's single-component list-style must produce the same canonical type. Preserve the difference between lower-alpha and lower-latin (likewise upper) in CSS values even though the marker glyphs coincide. A child inherits the selected enum. PR 1 owns the three-component expansion, image, position, serialization and animation matrix. L2 owns disclosure values. Strings and arbitrary counter names are outside this enum-based slice.

Static evidence at the parent, to reproduce with tests before production edits:

- crates/core/elidex-plugin/src/computed_style/text.rs declares disc, circle, square, decimal, decimal-leading-zero, lower-roman, upper-roman, lower-alpha, upper-alpha, lower-latin, upper-latin and none. The keyword_enum macro in computed_style/mod.rs supplies ASCII-insensitive from_keyword and canonical Display.
- crates/css/elidex-css/src/declaration.rs (builtin_parser), declaration/misc.rs (parse_list_style_shorthand) and crates/css/elidex-css-text/src/lib.rs (TextHandler::parse) each list just disc, circle, square, decimal and none. A registry invocation alone misses the direct handler because PropertyGrammar::select prefers the built-in.
- The shorthand peeks past the ident and treats every next token except bang as extra. Test a semicolon followed by another declaration independently of EOF and priority. The outer parse_declaration_block_with_registry already owns declaration termination and !important. In declaration/cssom.rs parse_value_for_property requires exhaustion for CSSOM and substitution. In parser.rs DeclarationListParser consumes optional priority and relies on the surrounding cssparser declaration parser to enforce the boundary. Verify that contract with an actual parsed sheet before removing the lookahead.

## §2. Production change

1. Add one list-style-type token parser next to parse_css_keyword in crates/core/elidex-plugin/src/lib.rs, with the existing Parser to Result<CssValue, ParseError> contract. Consume one expect_ident, decode via ListStyleType::from_keyword and return CssValue::Keyword using Display. Preserve handler errors for a non-ident and an unknown name. Keep the enum as the only production vocabulary. Avoid a generic macro change or another keyword table.
2. Route both built-in names through the same declaration adapter. Use try_parse for cursor rollback on failure and emit one list-style-type declaration on success. Retire the dedicated five-name shorthand branch in misc.rs. Ensure every caller checks the value boundary, including a substitution reparse. Keep the pending-value and CSS-wide branches before dispatch and the single-member mapping until PR 1.
3. Call the same parser from TextHandler::parse. Retain the existing resolve_keyword, keyword_from and resolve_inherited_keyword_enum paths. No new style storage, registry, VM-specific parse path or renderer parser. Keep the counter() and counters() argument grammar separate. Audit imports and update only stale descriptions of the five-keyword restriction.

Crossing invariants for §5:

- Entry × spelling × consumption. All three routes decode the same identifier. Only declaration callers enforce priority and exhaustion. The direct handler consumes one token.
- Entry × cascade × consumer. Sheet and inline declarations, including substituted values, must reach the same inherited enum. Equivalent glyphs must never erase the specified alias in computed reads.
- Spelling × consumer × bounds. Widen both Roman names together only after the range fix. Unknown identifiers cannot enter the formatter by silently becoming disc.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Lists 3 §3.4 | [text markers](https://drafts.csswg.org/css-lists-3/#text-markers) | represented names, none, inheritance | ListStyleType and TextHandler | all 12 | specified to computed |
| CSS Lists 3 §3.6 | [shorthand](https://drafts.csswg.org/css-lists-3/#list-style-property) | single type component | builtin_parser | all 12 | author declaration |
| CSS Counter Styles 3 §6.1 | [numeric](https://drafts.csswg.org/css-counter-styles-3/#simple-numeric) | padding and Roman range | format_counter_value | both cases | counter to marker |
| CSS Counter Styles 3 §6.2 | [alphabetic](https://drafts.csswg.org/css-counter-styles-3/#simple-alphabetic) | aliases and case | to_alpha | all four names | counter to marker |
| CSS Counter Styles 3 §3.7 | [fallback](https://drafts.csswg.org/css-counter-styles-3/#counter-style-fallback) | [generation step 2](https://drafts.csswg.org/css-counter-styles-3/#generate-a-counter) | to_roman | below and above range | out-of-range marker |
| CSS Counter Styles 3 §3.4 | [suffix](https://drafts.csswg.org/css-counter-styles-3/#counter-style-suffix) | initial period and space | emit_text_marker | text markers | formatted value to paint |
| CSS Counter Styles 3 §3.6 | [padding](https://drafts.csswg.org/css-counter-styles-3/#counter-style-pad) | negative sign counts toward width | format_counter_value | signed decimal | counter to marker |

This child covers one shared parser in the split program. The consumer rows constrain admission. They do not authorize a formatter change in this PR.

## §4. Consumer audit and landing dependency

In crates/css/elidex-style/src/counter.rs, format_counter_value handles all variants. Width two gives 00, 01, 10 and -1. The alpha loop handles 1, 26, 27 as a, z, aa and nonpositive values as decimal. Check uppercase and alias equivalence. generated_content.rs resolve_tree supplies the formatted text to the marker path. In crates/core/elidex-render/src/builder/paint/mod.rs, emit_list_marker_with_counter selects geometric bullets, none or emit_text_marker. For numeric and alphabetic styles the counter representation before marker decoration contains no punctuation. The current painter adds one period. CSS Lists 3 §3.4 uses the style's suffix, whose initial value is a period and a space (CSS Counter Styles 3 §3.4). The separate 0.3em gap in builder/mod.rs approximates spacing. Do not assert this width as the specified suffix. PM assigns the spacing discrepancy to Layout under #11-disclosure-counter-styles. PR 0 leaves paint unchanged.

**Blocker for widening Roman admission.** Both predefined Roman styles have range 1 through 3999. Generation step 2 and the initial fallback require decimal outside it. At the planning parent to_roman guards only nonpositive inputs. Its repeated 1000 subtraction yields MMMM for upper-roman at 4000 and scales with the counter value. After widening admission, a numbered item using a Roman style and a high starting value would expose the defect. L1 owns the independent prerequisite PR on l1-roman-counter-range (PM 1867). The defect is already reachable through counter(). Require tests for both cases at 0, 1, 4, 3999, 4000 and i32::MAX, with the maximum checked after the range guard is installed. Recheck the landed fix before widening admission. Keep all twelve keywords together.

## §5. Regression matrix and verification

Use this independent test oracle for the umbrella's Type × entry row. Do not derive expectations from from_keyword, Display or agreement between routes. The second column names ListStyleType variants.

| Canonical keyword | Expected enum | Parent admission |
|---|---|---|
| disc | Disc | accepts |
| circle | Circle | accepts |
| square | Square | accepts |
| decimal | Decimal | accepts |
| decimal-leading-zero | DecimalLeadingZero | rejects |
| lower-roman | LowerRoman | rejects |
| upper-roman | UpperRoman | rejects |
| lower-alpha | LowerAlpha | rejects |
| upper-alpha | UpperAlpha | rejects |
| lower-latin | LowerLatin | rejects |
| upper-latin | UpperLatin | rejects |
| none | None | accepts |

Use end-of-input without a semicolon for this matrix to isolate keyword admission from the separate boundary regression. For every row test canonical, mixed ASCII case and escaped spelling (escape the first character with its hexadecimal code and a terminating space). Pass each spelling through both list-style-type and list-style, each with and without a registry containing TextHandler. Also call TextHandler::parse directly on list-style-type for each spelling. It owns only the longhand. For each of these 180 cases require success, exactly one list-style-type declaration, the canonical keyword, resolution to the expected enum and the canonical keyword returned by get_computed. Use explicit assertions for the Latin aliases even where glyphs coincide.

Collect all mismatches before failing the matrix. Label each by keyword, spelling, route and registry mode. Retain the parent run showing each of the seven rejected names separately at all three entries (built-in longhand, built-in shorthand and direct handler). Verify the five controls pass on the parent. Repeat the full matrix after the change.

| Intersection | Test and expected outcome |
|---|---|
| Name × dispatch | Place the complete matrix in crates/css/elidex-css-text/src/tests.rs where the handler and both declaration paths are available. Keep declaration boundary fixtures in crates/css/elidex-css/src/declaration/tests/shorthand.rs. |
| Tokens × boundary | Use stylesheet parsing, inline declaration parsing and parse_value_for_property. Include escaped upper-roman, comments, EOF, semicolon, !important and following color. Reject a number, unknown ident, bare bang, duplicate type and trailing junk atomically. A prior valid declaration and following color survive. Keep position plus type rejected until PR 1. The value-only API rejects !important in its input. Check direct handler cursor position separately. |
| Cascade × representation | In crates/css/elidex-style/src/resolve/font_tests.rs feed parsed keywords through the ordinary computed path. Check root disc, explicit none, inherited parent, initial, unset, and separate Latin and alpha names. Check handler get_computed and preservation of pending var() and global expansion in declaration tests. In crates/css/elidex-style/src/tests/substitution.rs verify a variable supplying upper-latin through either property computes UpperLatin and an invalid substitution inherits the parent type. |
| Type × consumer | Run crates/css/elidex-style/src/counter/tests.rs and generated_content.rs tests. Compare 1, 4 and 27 across new families, plus §4 bounds. Verify the undecorated numeric and alphabetic counter strings contain no punctuation. In crates/core/elidex-render/src/builder/tests/counter.rs use test_font_family_strings and require a resolved font with glyphs for the expected letters, digits and period. Fail explicitly on missing font or glyphs. With an isolated marker and no body text, require a DisplayItem::Text and compare its glyph IDs with the independently expected string shaped in that font at the same size, including exactly one final period. An empty display list or absence of shapes cannot pass. Exclude gap width from the assertion. Keep existing display_types.rs bullet and suppression tests. |

Run only with the PM Cargo allocation. Capture parent failures using test-only changes, then rerun after the parser edit. Use cargo test --all-features -p elidex-css -p elidex-css-text -p elidex-style -p elidex-render list_style, then the same packages without the filter to include counter, marker and substitution suites. Run cargo test --all-features -p elidex-plugin and the normal Stage 2 checks. Record exact outcomes and inspect any newly activated author fixtures before requesting independent implementation review.

Inventory the proposed edit sites at the implementation base. Recheck the actual touch set before implementation and split any over-limit file with a cohesion seam in its own prerequisite PR. Obtain the independent child plan verdict, PM go and the §4 landing before implementation.
