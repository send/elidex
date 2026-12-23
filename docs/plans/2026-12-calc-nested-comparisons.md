# Preserve nested comparisons in CSS calculations

Plan for #11-calc-nested-comparison-functions after C1c. PM 2749 requested one review before implementation and two ordered commits in one PR. Keep both together through landing. Revisit the boundary with PM only if the diff exceeds about 1,500 lines. If split, prepare and land both back to back so main has no dormant variants.

## §1. What changes

In a 200px parent, `width:5px;width:calc(min(50%, 40px) + 2px)` currently leaves 5px. The winner must produce 42px and then 22px when the parent shrinks to 40px. The winning declaration stays the same. The selected branch can change even if the child inherits its computed width. The scope is comparison functions in the existing typed calc grammars. Keep the outer calc entry and existing property grammars. A separate extension to top-level functions, other math families or interpolation of unresolved comparisons is outside this change. Track comparison interpolation under #11-clamped-length-percentage-interpolation.

### Stage 1. Represent, simplify and read

Extend CalcExpr in crates/core/elidex-plugin/src/values.rs with variadic min and max and a three-position clamp. Represent each unbounded side by an absent operand. Preserve function and argument order for declared serialization and reparse. Visit every operand for percentage detection and dimensional type inference, including unselected branches. Check each comparison for a common type. In the supported grammar, numbers agree with numbers and length/percentage terms agree in a length-percentage context. Unitless zero remains a number inside arithmetic. Preserve the existing product and divisor restrictions.

In crates/core/elidex-plugin/src/css_resolve.rs extend resolve_calc_typed into the sole calculation fold. Let its leaf adapter map units to binary64 pixels using either ResolveContext or the media environment. Pass a definite percentage basis explicitly. Without one, keep the linear pair for ordinary sums. When a comparison depends on percentages, store its simplified operands, arithmetic above it and the property range behind the shared MixedLength allocation. Keep scalar fields inline. Resolve relative units against the declaring element once. Never capture a DOM entity, a parent reference or a mutable environment in a computed value.

Use the same operator reduction for specified inputs and resuming the computed tree. A known basis substitutes percentages at the leaves before comparing. At an indefinite basis preserve a present 0% and percentage cancellation. Reduce independent subtrees immediately. For order-sensitive operations keep subtraction and division direction. A comparison tainted by NaN propagates NaN, min favors negative zero and max positive zero. Clamp evaluates max(lower, min(center, upper)), omitting missing sides. Apply range restrictions and zero censorship only at the owning outer boundary. Retain existing cyclic reference decisions in layout, including replacing cyclic percentages with zero for intrinsic gaps and compressible minimum contributions. Preserve deferred computation in Dimension and FlexBasis, equality by value, CSSOM and animation endpoint transport. Only unresolved comparisons sample discretely. The property range on a linear sum does not prevent interpolation.

Replace the assumption that every mixed value has a pair of coefficients. Audit MixedLength terms, ComputedLengthPercentage conversion, calc_length_percentage, absolute_calc and all projections. Use an exhaustive distinction between a pair and a deferred tree. Background axes must carry the latter to paint. A request for an independent length must fail explicitly on a dependent calculation. Keep the media environment's unit rules and f64 precision, replacing the separate recursion in media/eval.rs with the plugin fold. Branch-independent classification still traverses all leaves. Do not evaluate skipped arguments lazily to bypass typing or unsupported units.

### Stage 2. Admit syntax and run complete paths

Extend parse_calc_value in crates/core/elidex-plugin/src/css_resolve/strict.rs using the existing nested-block parser and parse_calc_sum for every argument. Compare function names ASCII case-insensitively. Require a nonempty list for min/max, exactly three positions for clamp, and allow none only as a complete lower or upper argument of clamp. Reject trailing commas, leftover tokens, whitespace mistakes around binary plus/minus, empty arguments and unknown functions. Count each node once including function nodes. All siblings share MAX_CALC_NODES (256) and nesting consumes MAX_CALC_DEPTH (32) across calc, parentheses and comparison functions. Preserve the parser's bounded work on failure. Commit parser activation with the declaration, cascade, layout, query and paint regressions.

### Shared parser consumers

Inventory verified 2026-12-23 at 5bdfd675. Search with `rg -n 'parse_(typed_calc|calc|length|literal_length|non_negative_length|flex_factor|flex_basis)' crates` and follow imports, callbacks and registered handlers. Also search `rg -n 'CalcExpr::|CssValue::Calc|calc_length_percentage|absolute_calc' crates`. Paths below are under the named crate's src directory. The common failure today is rejection before a comparison reaches these readers.

| Entry and dispatch | Current behavior for accepted arithmetic | Comparison handling and checks |
|---|---|---|
| elidex-plugin css_resolve/strict.rs and css_resolve.rs wrappers | parse_length filters percentages, parse_length_or_percentage admits calc, nonnegative and auto wrappers handle literals and keywords | Walk the whole tree even for a branch that loses. Keep the literal-only wrapper separate. |
| elidex-css lib.rs parse_raw_token_value and declaration substitution | Pending var tokens survive capture. The exhaustive typed fallback tries strict length/percentage/auto before raw tokens | Reparse substituted winners once in their property grammar. Test valid fallback, invalid substitution and preservation of raw custom text. |
| elidex-css declaration.rs and declaration/misc.rs, elidex-css-box lib.rs | Width, height, minima, maxima, padding, margins and insets project to Dimension. Four-side parsers expand shorthand. Registered margin and inset literal wrappers have narrower admission | Retain the computed tree wherever strict math is accepted. Check shorthand, longhand, registration, inherited values and current physical versus inline bases. Preserve keyword alternatives. |
| declaration/misc.rs parse_gap_value and elidex-css-box | Gaps use spacing dimensions, sizing and placement supply their references | Resolve comparisons against the same axis at each phase. Test cyclic and definite zero separately. |
| declaration/box_model.rs border components, declaration.rs corner longhands, declaration/misc.rs radius and spacing, elidex-css-box and elidex-css-table | Some built-ins accept broader length/percentage tokens than their scalar readers. Registered border spacing is literal-only. Stored widths and radii are pixels | Compute independent comparisons. For a grammar restricted to lengths reject percentage-bearing comparisons before replacing a valid declaration. Preserve the existing restricted radius subset. Never substitute a fictional zero for missing box geometry. |
| declaration/font.rs and misc.rs spacing, elidex-css-text lib.rs and elidex-style resolve/font.rs | Font shorthand and longhands resolve font size against parent, line height against current font and spacing as lengths | Keep the same bases across font inheritance and computed reads. Reject percentage terms in length-only spacing. |
| declaration/misc.rs vertical align and elidex-style resolve/mod.rs | Built-in calc uses computed line height. elidex-css-float registered literal path bypasses strict math | Supply the element's line height to the fold. Check the existing keyword and literal paths. |
| declaration/flex.rs, declaration.rs and elidex-css-flex lib.rs | Shorthand tries grow, shrink and basis in both orders. Scalar factors require number type. Basis stores a dimension or keyword | Compare numbers without a basis, enforce nonnegative factors after evaluation and defer dependent basis to the main axis. Check ambiguity and auto/content. |
| declaration/grid.rs and elidex-css-grid parse.rs, both grid resolvers | Track size and minmax breadth use absolute_calc. A dependent calculation falls back to auto | Fold independent expressions. Keep the existing track subset explicit and exclude unsupported dependent comparisons before they can silently replace a valid track with auto. Check both dispatch paths. |
| elidex-css-transform parse.rs and lib.rs | Origin components use strict dimensions, perspective requires a length, transform length-only helper uses literals | Defer X/Y to the reference box used by the matrix and CSSOM. Walk all perspective operands to reject percentages. |
| elidex-css-background position.rs, parse.rs, resolve.rs and lib.rs, elidex-render builder/paint/mod.rs | Position and size share BgPositionAxis. The affine payload is projected to CSS and resolved against different references | Preserve comparisons through layer lists and the getter. Size uses the positioning area and nonnegative range. Position uses the signed area minus image size, with no nonnegative clamp. |
| elidex-css page/size.rs and elidex-style page.rs | Page descriptors accept one or two lengths, with separate named sizes and orientation | Evaluate independent lengths with page units and reject percentages anywhere. Keep the whole-descriptor check. |
| elidex-css media/parse.rs, media/eval.rs, media/types.rs and media/serialize.rs | parse_mf_value tries strict length calc, calc_has_length and physical-unit checks traverse arithmetic, evaluation uses query units | Traverse each operand, exclude percentages and unsupported feature types, reuse the fold with query units and round-trip declared query text. Other #11-media-css-values-fidelity cases stay separate. |

Literal-only routes are controls. In particular css_resolve::parse_length_or_percentage delegates to parse_literal_length_or_percentage, unlike the strict function of the same name. Column width and transform length-only token readers keep their current admission. Before activation verify registration and built-in precedence for each route. A newly admitted value must reach a typed reader or be rejected in the property's existing unsupported subset. No fallback to zero, auto or reparsing computed text to fit a narrower type.

## §2. Coupled invariants and edge matrix

| Intersection | Why the boundary matters | Falsifying check |
|---|---|---|
| Parsing × types × rollback | One invalid arm invalidates the comparison even when the other wins | Preserve 5px for min(1px, 2), empty max, extra clamp argument, none in the center and calc with trailing junk. Test one-argument min, three-argument max, clamp(none, 4px, none) and both sides of each budget, including wide sibling lists. |
| Relative units × inheritance × selection | Relative units freeze in the declaring element while percentages rebind | In a 200px container use calc(min(50%, 2em) + 2px) with 20px font. Expect 42px, then 23px for an inheriting child with 10px font and a 42px basis. Changing only the outer basis to 40px yields 22px then 13px. |
| Signed basis × arithmetic × range | Comparing coefficients or clamping leaves picks the wrong branch | Position with calc(min(50%, 40px) + 2px) gives 42, 22, −18 for differences 200, 40, −40. Check zero and missing basis independently. Size with calc(max(-8px, -4px) + 6px) gives 2px. |
| Nested clamp × type × exceptional values | Clamp's lower bound wins conflicts. Numeric factors and dimensional sums have different outputs | Clamp(8px, 4px, 6px) inside calc gives 8px. Compare number factors in flex shorthand, reject a length factor. Test signed zero by reciprocal, 0/0 in one branch and an outer negative result. |
| Declaration × CSSOM × animation | A serialized value cannot be used as storage | Reparse declared text, compare independently allocated equivalent trees, inspect hidden computed and visible used widths. Sample at 25% and 75% with an unresolved comparison and a linear control. Ensure no new transition for equal trees. |
| Environment × media × traversal | A physical or relative unit can be hidden in a losing arm | Re-evaluate the same parsed query under different viewport and initial font dimensions. Retain unsupported-unit behavior and inspect every leaf. |
| Geometry × repeated layout × cost | Shared expressions must survive repeated layout without copying whole subtrees | Measure a flat list and a deep nest at the limits. Confirm bounded traversal per fold, no distribution over alternatives and no new allocation for scalar widths. Compare ComputedStyle size and C1c scalar benchmark before and after. |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| css-values-4 §10.2 Comparison Functions | compare typed arguments | min, max, clamp, none, conflicting bounds | strict parser and shared fold | yes | yes |
| css-values-4 §10.8 Syntax | consume nested argument sums | lists, grouping, commas, limits | parse_calc_value | comparisons | yes |
| css-values-4 §10.9 Type Checking | require consistent arguments | number and length-percentage | infer_calc_type | supported types | yes |
| css-values-4 §10.9.2 Infinities, NaN, and Signed Zero | choose extrema | exceptional operands | shared fold | comparisons | yes |
| css-values-4 §10.10.1 Simplification | reduce known subtrees | independent and dependent leaves | resolve_calc_typed | supported tree | yes |
| css-values-4 §10.11 Computed Value | preserve unresolved expressions | relative and inherited values | Dimension and FlexBasis | shared readers | yes |
| css-values-4 §10.12 Range Checking | apply outer bounds | known and deferred | property range | shared readers | yes |
| css-values-4 §10.13 Serialization | emit grouped text | declared and computed | CalcExpr and computed projection | supported tree | yes |
| css-values-4 §10.14 Combination of Math Functions | keep existing interpolation boundary | sums and deferred comparisons | animation | comparison interpolation deferred | yes |
| css-backgrounds-3 §2.6 Positioning Images | reference difference | positive and negative | paint | numeric axes | yes |
| css-backgrounds-3 §2.9 Sizing Images | positioning area | explicit size | background size | numeric axes | yes |
| css-flexbox-1 §7.2 Components of Flexibility | route factors and basis | scalar and length | flex handler | numeric inputs | yes |
| mediaqueries-4 §1.3 Units | supply query units | absolute and relative | media evaluator | length queries | yes |
| cssom-1 §9 Resolved Values | choose computed or used | hidden and rendered | shell integration | width and origin | yes |

Breadth K=5, M=14. Split by commit under PM 2749. The same parser serves every row, so both commits must pass together before landing. Heading checks use webref heading with the level-qualified modules and webref body css-values-4 comp-func.

### §3.1 User-input touch audit

Author sheets, inline mutations, substituted values, keyframes, queries and page rules supply untrusted tokens. Bound parsing before allocating further children. Reject non-exhaustive argument parses and do not reset counters on function entry. Preserve nonfinite arithmetic until the existing typed output boundary. The plugin owns the fold and contains no renderer or DOM handles. Layout and paint provide only the reference they own.

## §4. Verification and rollback

Run direct tree tests in stage 1 and red-first public declaration checks in stage 2. Exercise both registered and built-in paths. Capture the source inventory again after activation. Run the touched crate suites with all features, both Clippy configurations, formatting, private documentation, trip-wires and the ECS and BX-0 ratchets on the combined head. Record actual diff size and tests in the PR. Roll back both commits together if activation exposes a reader that loses the comparison. Do not merge a parser-only fix.
