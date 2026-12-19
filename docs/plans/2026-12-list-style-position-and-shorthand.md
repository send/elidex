# List marker position and list-style expansion

Draft for PM 1830 · L1 · #11-list-style-position-and-shorthand · base 30ef1bfa · [F-17 dependency](https://github.com/send/elidex/blob/bbe45fb147a057f4796ca642ab1db9ce57de7b88/docs/plans/2026-11-list-counter-ua-rule-and-hints.md#L1684-L1706)

## §1. Outcome and decisions before implementation

A list item can inherit a marker position from its parent. A declaration such as `list-style: square inside` must supply both values, and a later `list-style: circle` must restore `outside` even if the parent says `inside`. The same declaration must have the same effect through a sheet, inline CSS, CSSOM writes and substitution. A bad trailing token must leave the earlier declaration intact.

This is the L1 CSS value prerequisite for Layout F-17 and the document summary rule (PM 1148, 1150 and 1830). Keep the UA sheet unchanged. L2 owns the disclosure counter styles, glyphs and the complete summary rule. Once L2 adds the two keywords to ListStyleType, the shared parser must accept `disclosure-closed inside` and the reversed order without another allowlist. Prove that contract in L1 with existing types. Do not admit a keyword whose type cannot be represented. Coordinate the new positive disclosure cases with F-17.

PM 1830 fixes the boundary. PR 0 closes #11-list-style-type-parser-triplicate independently. Audit newly reachable formatters and painters before widening admission. Raise any incorrect output with PM and Layout before landing. PR 1 owns parsing, computed values, inheritance, discrete animation and invalidation for type, position and image, plus shorthand expansion and CSSOM serialization. The [serialization program](2026-07-shorthand-serialization-handler-dispatch.md) prerequisite is the complete three-member mapping in PR 1.

L2 owns inline placement and marker paint under #11-disclosure-counter-styles / F-17, then #11-ua-details-summary-first-of-type-display. Inside needs a first inline box, wrapping, writing modes and suppression of duplicate outside paint. A computed keyword alone cannot unblock that UA rule. Layout owns image acquisition and marker image painting under the proposed §6 receiver. L1 leaves resource requests and geometry to those consumers.

## §2. Proposed PR boundaries and invariants

Each slice gets a child plan, parent failure evidence and an independent plan gate before implementation. Keep separate commits and PRs. No code in this umbrella.

| Slice | Deliverable | Exit |
|---|---|---|
| 0 · shared type admission | One keyword decoder shared by the built-in longhand, TextHandler and current shorthand. Preserve single-component shorthand behavior until PR 1. | Every enum keyword parses identically on the three paths, preserves canonical spelling and resolves into the matching enum. No new position syntax yet. |
| 1 · position, image and expansion | Add the two inherited fields and longhands, share image grammar, cover all three animation paths and implement expansion and serialization together. | All permutations, omitted resets, pending values, CSSOM round trips and computed reads agree. F-17 can extend the keyword set at one site. |

At 30ef1bfa the three allowlists are in crates/css/elidex-css/src/declaration.rs (builtin_parser), declaration/misc.rs (parse_list_style_shorthand) and crates/css/elidex-css-text/src/lib.rs (TextHandler::parse). All accept disc, circle, square, decimal and none. The keyword_enum declaration in crates/core/elidex-plugin/src/computed_style/text.rs also contains decimal-leading-zero, lower/upper-roman, lower/upper-alpha and lower/upper-latin. Its generated from_keyword is ASCII-insensitive. Use the existing plugin layer shared by both crates. Consume a decoded ident once and use the enum's canonical spelling. Keep the declaration cursor and priority handling in their existing owners. Check direct handler tests separately because PropertyGrammar::select prefers a built-in parser even with a registry. Leave counter() and counters() argument fallback semantics outside this property grammar.

Add ListStylePosition with Outside as its default and Inside as the other value. Store it next to list_style_type on ComputedStyle. Export through the same plugin boundaries. Cover TextHandler registration, parse, initial_value, is_inherited, affects_layout, resolve and get_computed, plus the ordinary inherited keyword path in crates/css/elidex-style/src/resolve/font.rs. Check both property registry and registry-free reads. Use the existing discrete keyword machinery in crates/css/elidex-css-anim/src/interpolate.rs and apply.rs. Preserve the computed keyword independently of the eventual marker geometry. No DOM walker, per-node cache, VM property algorithm or new registry.

Store one computed image beside the marker keywords, initially none. Share a single-image token parser between TextHandler, the built-in shorthand and background-image. Extract the URL and gradient logic from crates/css/elidex-css-background/src/parse.rs (parse_bg_image and gradient helpers) into their dependency elidex-css. Leave layer lists in background. A reverse dependency creates a cycle. Preserve the background grammar with differential fixtures. Share CSS value conversions at the lowest common layer. Audit resolve_bg_image in resolve.rs and bg_image_to_css_value in lib.rs before reuse. Preserve computed lengths, colors, percentages and gradient directions through CSSOM and animation without baking in paint geometry. Carry the declaration's resource base through substitution and compute relative URLs against the appropriate sheet or container, retaining fragment-only semantics. Trace base propagation in the child plan and raise any missing carrier before implementation. No fetching during style resolution.

Apply the same handler and registry-free coverage to image as to position. For animation select the complete computed image at the discrete boundary even for two compatible gradients. Use the same field for inheritance, computed reads and application. Invalidate affected descendants and layout on changes.

Consume position, image and type in any order using decoded tokens. Accumulate locally until the whole declaration is valid. Reserve each explicit non-none component once. Count none separately. Reject more occurrences than unfilled image and type roles. If present, apply none to every unfilled such role. Reject empty input, duplicate roles, trailing garbage and mixed CSS-wide values. Leave priority and exhaustion to parse_declaration_block_with_registry. Expand in grammar order with defaults outside, none, disc even for inherited properties. Keep shorthand_longhands, declaration_members and shorthand_family identical. Use common CSS-wide expansion and retain the pending shorthand until substitution. Reparse once for the still-winning members through the existing cascade.

Use elidex-style::serialize_shorthand_value and its first-member CssPropertyHandler::serialize_shorthand dispatch to TextHandler. Preserve common priority, CSS-wide and pending checks. Serialize in grammar order, omitting only components that reconstruct the same tuple. Both none roles may collapse to one none. Keep explicit type none with a real image. Never shorten the initial tuple to none. Return empty for missing or incompatible members. Verify inline_property_value and remove_declarations in crates/dom/elidex-dom-api/src/style.rs and rule operations in cssom_sheet.rs through ScriptSession. Do not recover stale longhands from beneath a pending override.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Lists 3 §3.4 | [text markers](https://drafts.csswg.org/css-lists-3/#text-markers) | supported names and none | ListStyleType and TextHandler | every represented keyword | property and shorthand |
| CSS Lists 3 §3.5 | [position](https://drafts.csswg.org/css-lists-3/#list-style-position-property) | inherited computed keyword, discrete | ComputedStyle and TextHandler | outside, inside | parent to item |
| CSS Lists 3 §3.3 | [image](https://drafts.csswg.org/css-lists-3/#image-markers) | computed image, inherited, discrete | TextHandler and animation apply | none, URL, gradient | declaration |
| CSS Lists 3 §3.6 | [unordered components](https://drafts.csswg.org/css-lists-3/#list-style-property) | assign none to unfilled roles | parse_list_style_shorthand | permutations and conflicts | sheet and inline |
| CSS Cascade 5 §3 | [expand and reset](https://drafts.csswg.org/css-cascade-5/#shorthand) | omitted, explicit, important | shorthand_longhands | every member | cascade |
| CSS Cascade 5 §7.3.3 | [unset](https://drafts.csswg.org/css-cascade-5/#inherit-initial) | inherited value | resolve_inherited_keyword_enum | parent, root | style |
| CSS Values 5 §A | [pending substitution](https://drafts.csswg.org/css-values-5/#arbitrary-substitution) | per-member cascade and reparse | declaration_members | valid, missing, invalid | custom properties |
| CSSOM §6.6.1 | [declaration operations](https://drafts.csswg.org/cssom-1/#the-cssstyledeclaration-interface) | set, remove, priority | shorthand_family | missing and mixed priority | inline and rule CSSOM |
| CSS Images 3 §2 | [image values](https://drafts.csswg.org/css-images-3/#image-values) | compute a single image | shared image parser and TextHandler | URL and gradients | sheet and inline |
| CSS Values 4 §4.5.1 | [relative URLs](https://drafts.csswg.org/css-values-4/#urls) | resource base | declaration to computed image | external, embedded, local fragment | substitution and direct |
| CSSOM §6.7.2 | [serialization](https://drafts.csswg.org/cssom-1/#serializing-css-values) | canonical omission and round trip | serialize_shorthand_value and TextHandler | all three members | specified and computed reads |

The six-spec split separates admission from family semantics. Keep the PR 1 mapping, expansion and serialization atomic because changing the member set changes both cascade and CSSOM reads. Recheck the project-pinned sections for each child. The shorthand accepts all three roles using their longhand grammars. The type vocabulary here covers the twelve represented keywords. Arbitrary counter names and strings remain outside that vocabulary. Inventory unsupported image syntax against the shared parser before the child gate and report gaps to PM.

## §4. Regression matrix

Capture red cases before production changes. Existing tests parse_list_style_shorthand and parse_list_style_shorthand_with_important in crates/css/elidex-css/src/declaration/tests/shorthand.rs assume one declaration. Change those assertions only with the expansion in PR 1. Keep the existing invalid-value suite and the property-family member equality test.

| Intersection | Fixtures and expected observations |
|---|---|
| Type × entry | Round-trip every built-in keyword through the longhand, direct handler and shorthand, with mixed case and escaped spelling. Check lower-latin and lower-alpha preserve distinct specified names. Verify positive values 1, 4 and 27 in existing counter formatters and inspect bounds, zero and negatives before widening admission. |
| Order × defaults | Both orders of square and inside give inside/square. Position alone gives inside/disc. Decimal alone gives outside/decimal. On a parent with inside and square, a child with no declarations inherits both. A child with list-style: outside gets outside/disc. |
| None × ambiguity | none gives outside/none. inside none gives inside/none. none disc and disc none give outside/disc. All permutations of inside, none, square give inside/square. none none fills both none roles. Reject none none disc, none none none, inside outside, disc circle and duplicate same keywords atomically. |
| Tokenization × priority | Comments between tokens, adjacent punctuation, an escaped ident and mixed case. A valid trailing !important applies to every member. A bare bang, trailing junk, malformed URL, layer list or mixed initial inside drops the whole declaration. Preserve following declarations and earlier winners. |
| Cascade × substitution | Test inherit, initial, unset and supported revert paths. Override one member before and after the shorthand, including mixed priorities. A valid variable supplies all three components. A missing variable with fallback uses it. A duplicate-position substitution invalidates only the still-winning members, which inherit instead of reviving defeated declarations. |
| CSSOM × mutations | Compare parsed sheets, style attributes, setProperty, rule style writes and removal. Check priority and all three longhand values, no change on invalid writes, canonical computed keywords after a normal style pass, and restoration of inherited values after removal. Keep the same parent and child handles and the same sheet. |
| Image × substitution | Permute inside, url(b.png) and square in all six orders. Compare direct and substituted URLs from distinct sheet and document bases. Check escaped URLs, fragment references, linear, radial and conic gradients with internal commas. A subsequent square resets image to none. Inherit a computed URL without rebasing. |
| Image × none | none url(b.png) in either order keeps the URL and suppresses type. Reject none disc url(b.png), two images and none none url(b.png). Compare each shorthand with the three explicit longhands. |
| Serialization × priority | Reparse serialized default, two-none, image-only, image with type none and full tuples. Check identical CSS-wide keywords, mixed keywords, missing members, mixed priorities, intact pending shorthand and one overwritten pending member. Compare inline and rule getters before and after mutation. |
| Animation × inheritance | Exercise discrete samples on either side of 0.5 and at the boundary. For each of type, position and image (including gradient to gradient), check the applied field, a later static style pass and inherited descendants. No interpolation of marker geometry. |
| Consumer × ownership | Capture UA and author fixture changes before landing. L2 tests both disclosure names, state changes and absence of a second inherited marker when it owns the values. Verify actual inside wrapping and outside placement in the agreed layout work. |

## §5. Execution and handoff

For each child identify exact test files, command filters, owner boundaries and expected failures before requesting the plan gate. Inventory source and test files at that base. Split any file over 1000 lines with a real cohesion seam in a standalone prerequisite PR before touching it for the feature. Exercise the affected subset of elidex-plugin, elidex-css, elidex-css-text, elidex-css-background, elidex-style, elidex-css-anim, elidex-dom-api and elidex-js with all features, plus shell when a turn is observed. Use the existing layout and paint tests for newly reachable marker types. Inventory literal and generated list-style values in author fixtures and both UA sheets. Use local equivalents of the supported CSS Lists grammar, computed value and CSSOM cases, and record any upstream WPT run separately.

Each implementation needs a PM Cargo allocation, local CI, independent implementation review and a separate push decision. Report the exact admitted subset and any outstanding receivers before handing off to F-17. Do not close a layout, image, serialization or disclosure obligation based solely on a successful parse.

## §6. Proposed receiver for PM registration

<!-- BEGIN #11-list-style-image-fetch-and-marker-paint -->
### #11-list-style-image-fetch-and-marker-paint

**Defect/Gap** — A valid computed marker image needs resource loading, sizing and paint when marker content is normal. The type-only guard in crates/core/elidex-render/src/builder/walk.rs (maybe_emit_list_marker) suppresses even valid images when type is none. Coordinate crates/css/elidex-style/src/generated_content.rs (resolve_tree, the list-item text marker gate) with crates/core/elidex-render/src/builder/paint/mod.rs (emit_list_marker_with_counter). Use the existing resource policy and invalidate on load, error or replacement. Give a valid image precedence, use the default 1em square for sizing where required and fall back to type on invalid images. Cover gradients, type none, inside and outside without duplicate markers.

**Spec** — [CSS Lists 3 §3.3](https://drafts.csswg.org/css-lists-3/#image-markers), [§3.4](https://drafts.csswg.org/css-lists-3/#text-markers) and [§3.5](https://drafts.csswg.org/css-lists-3/#list-style-position-property).

**Owner** — Layout. **Trigger** — PR 1 exposes the computed image. Coordinate with L2 F-17 before changing shared marker placement. **Re-eval-date**: 2026-12-31.
<!-- END #11-list-style-image-fetch-and-marker-paint -->
