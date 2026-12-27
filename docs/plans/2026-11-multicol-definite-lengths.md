# Resolve column widths and paint snapped column rules

3c.3 follows the Text and Table plans at decff274 and 3a03bce0. At 62e5bc791 the Text and Table plans have landed, but their registered spacing parsers still have literal-only paths. Verify their implementation evidence separately before closing the reader set for N. Column measure and column-rule thickness have different used-value rules.

## §1. Delivery order

### 3c.3a Column measure and count

Leave rule admission unchanged. Migrate the width arm of columns in declaration/misc.rs and the MulticolHandler column-width longhand to one nonnegative, percentage-free length entry in plugin css_resolve/strict.rs. Build on strict::parse_length, which already checks the type and excludes percentages throughout a calculation. Reject negative literals and defer calculated clamping to resolution. The existing css_resolve::parse_non_negative_length accepts only literals and serves the registered Table axes. Leave that consumer with 3c.2. Retain the existing keyword and count parsers. The declaration layer supplies a bounded value and attaches priority after complete expansion, including for inline declarations and T’s receiving-property reparse. Require exhaustion within the bounded input. Use the ordinary style writer and registered handler with the same G evaluation and 3c.1 font context.

Parse columns once. Hold an ambiguous auto until the other component determines its role. A count pairs with an automatic width, a length pairs with an automatic count, and two auto keywords fill both roles. Reject duplicate explicit counts, duplicate lengths and excess components.

Both computed column-width writers already use resolve_non_negative_dimension (#1166). Keep that path and the existing Dimension readback. The multicol eligibility check already tests is_auto. For column-width keep auto distinct from a specified zero. Preserve the computed length, including 0 and 0.5 CSS px. In compute_column_geometry apply the 1 CSS px minimum to the specified width used to calculate count. Use the available inline extent of that layout invocation, including on resumption. Replace the positive-only filter in layout-multicol/src/algo.rs so finite zero still participates. Keep gap handling, redistribution of available room and the existing overflow limit in fill.rs. The latter limits filled columns, not the geometry formula.

### 3c.3b Column rules and output scale

After 3c.3a, use the same length parser for column-rule and column-rule-width. Keep the border grammar unchanged. For column-rule-width compute the nonnegative absolute length then snap as a line width at the target device scale. Use one computed width operation for style/resolve/box_model and the registered writer. Supply device pixels per CSS pixel via the style resolution context. For screen, DeviceFacts already supplies MediaEnvironment.resolution_dppx. Screen reuse already compares the full media environment. Carry this same binary64 scale into ResolveContext at apply_document_style and retain it through the element font update and registered dispatch. Test a scale-only change at fixed logical size through the existing reuse check.

For newly created frames check the inherited device scale. Existing frames retain their creation-time device facts. Live propagation and cached display list updates belong to #11-iframe-device-fact-live-propagation, including readback of snapped column-rule-width.

For print, build_paged_pipeline is currently a test entry with no actual print target. Check both walks and subsequent screen restoration. Pass an explicit output scale from the print target through build_paged_pipeline and prepare_print_style to the print media environment, preliminary root and final walk. Preserve 1 dppx for the current CSS-pixel output when no raster density is specified. Test the headless entry using explicit scales.

The ordinary computed-width writer selects the effective specified width, including initial medium when no declaration wins, and applies the shared operation exactly once per style resolution. On the document root inherit selects the initial medium per css-cascade-5 §7.2. Snap that initial at the target scale before using a synthetic parent. From a real parent copy an explicitly inherited computed width without snapping a rounded CSS pixel value again. Remove the ordinary writer’s none/hidden zeroing. In emit_column_rules extend the existing none and zero checks to hidden, retaining the populated-segment and zero-extent checks. Preserve medium’s existing 3px control and its declared serialization fidelity disposition (C-16).

Check both width readers in css-anim/interpolate.rs and shell/animation.rs. Carry the scale into the separate animation context and initial-value lookup in style/resolve/mod.rs. Verify the initial rule endpoint at 1.5 dppx reads 8/3px. keyframe_index.rs and apply.rs currently do not write either width.

## §2. Crossing checks

Run the columns and column-width parts in 3c.3a and the rule parts in 3c.3b. For each shorthand and longhand use CSSOM setProperty, save the style attribute and reparse it. Check the component values and priority after reload. In 12px with zero gap verify columns:0.5px 20 selects 12 columns and columns:0 2 selects two. In the latter case zero is the width.

The coupled invariants are declaration identity, computed values at the output scale and used geometry.

- Declaration × computation: direct, substituted and registered widths share grammar, range and font context, including defaults and invalid winners.
- Declaration × geometry: omitted and zero widths stay distinct through count selection. Rule styles suppress drawing without erasing a width that a solid child can inherit.
- Computation × geometry: only the count calculation floors column width at 1 CSS px. The rule rectangle consumes the already snapped width at the same scale as the style walk.

| Crossing | Producer → consumer | Required observation |
|---|---|---|
| Shorthand × registered width | Built-in and T reparse → ordinary style and registered longhands | columns:calc(12pt + 1px) 2 gives 17px and count 2. column-rule:solid calc(12pt + 1px) gives solid and 17px at 1 dppx. Repeat in reverse component order, via var holding the full value and via equivalent longhands. Inspect all expanded fields, including default currentcolor. Exercise unitless zero, 12pt, deferred units, 10bogus and a percentage hidden inside calc. |
| Cascade × component reset | Bounded declaration lists → winning longhands | Start with 3px/count 4 or solid/3px/red. An invalid direct shorthand with a third columns item or duplicate rule width keeps all earlier fields. A winning invalid var shorthand resets columns to auto/auto or rule to medium/none/currentcolor. Compare computed color with a distinct element color. Verify a following color declaration survives and !important reaches all components. |
| Computed width × geometry | Computed column-width → actual count and placement | In 12 CSS px, zero gap, auto count, both calc(1px - 1px) and 0.5px compute to their exact values and select 12 columns. A literal negative after 3px retains 3px and four columns; calc(1px - 2px) wins, computes zero and selects 12. Use short labeled fragments and a definite column height to observe adjacent column offsets. With both width and count auto there is no multicol container; with width auto and count 2 expect two columns. |
| New fragment × available width | Paged layout → resumed column geometry | Resume the same 3px-width, auto-count group from a 12px area into a 9px area, zero gap. Inspect counts 4 then 3 and the next labeled source contribution using the existing pagination contract. Prerequisite: `#11-multicol-fragmentation`, since a multicol does not yet resume across pages (PM 2729). |
| Computed rule × paint | Output scale and style → computed readback and rule drawing | At 1 dppx, calc(.25px + .25px) computes to 1 CSS px for solid, none and hidden. At 2 dppx it computes to 0.5 CSS px for all three. Set two populated columns and an 8px gap. Inspect both computed routes and actual rule commands: solid spans one device pixel at each scale, none and hidden emit no stroke. A zero length stays zero and emits no stroke. Rerun the same document with only the output scale changed and inspect new computed fields and draw commands. |

Starting from columns:3px 4, test each replacement directly and through a whole-value var. Both auto 2 and 2 auto yield width auto and count 2. Both auto 12pt and 12pt auto yield 16px and count auto. auto auto restores both initial fields. Invalid duplicate counts (2 3) or lengths (2px 3px) preserve 3px/4 directly and reset both fields through a winning invalid substitution.

At 1.5 dppx verify root inherit, explicit initial, unset and invalid var substitution yield 8/3px. Compare a solid child inheriting a hidden parent’s 3.5px rule with a directly specified solid control. Both yield 5/1.5 CSS px. Snapping the inherited f32 again would lose one device pixel. At 1.5 dppx compare column-rule-style:solid alone, column-rule:solid, explicit medium with solid style, and the registered handler resolving its initial width with solid style. All four must read back 8/3 CSS px (3 × 1.5 = 4.5 device pixels, snapped to 4). Inspect the solid rule rectangle at four device pixels. Re-resolve the same fixtures after changing only scale to 1 dppx; expect 3 CSS px and three device pixels on every route.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| css-multicol-1 §3.1 Column width | compute width | auto, zero, positive | style and registered writer | both arms | yes |
| css-multicol-1 §3.3 Columns shorthand | expand width and count | either order, invalid winner | declaration parser and T | both components | yes |
| css-multicol-1 §3.4 Pseudo-algorithm | calculate used count | specified width, explicit count, available room | layout-multicol | supported branches | yes |
| css-multicol-1 §4.3 Column rule style | suppress rule at use | solid, none, hidden | rule paint | suppression branches | yes |
| css-multicol-1 §4.4 Column rule width | compute snapped absolute length | numeric and keyword | style and registered writer | width arms | yes |
| css-multicol-1 §4.5 Column rule shorthand | expand constituent declarations | omitted, explicit, invalid | shorthand and longhands | all components | yes |
| css-values-4 §6 Distance Units (snap as a line width) | snap as a line width | zero, subpixel, scale change | shared computed-width operation | line-width snapping | yes |
| css-values-4 §9.1 Numeric Functions | parse typed math | length and percentage rejection | strict length parser | numeric arms | yes |
| css-values-4 §10.12 Range Checking | enforce nonnegative range | literal invalid and calculated clamp | G to computed widths | numeric arms | yes |

Check WPT css/css-multicol/zero-column-width-computed-style.html, zero-column-width-layout.html and parsing/column-width-computed.html at e00a7b14e8e3d9c04933e29ed247baf76c60706e. Record each applicable assertion, result, runner and revision in the implementation PR. Run the all-features parser, plugin, style, Multicol handler, layout-multicol, render and shell tests; place parsing cases in declaration/tests/shorthand.rs (767 lines), registered readback in css-multicol/src/lib.rs (598), count and offsets in layout-multicol/src/tests/geometry.rs (563) and rule rectangles in builder/paint/tests.rs (736). At 62e5bc791 the production declaration/misc.rs, style resolve/box_model/mod.rs, render builder/paint/mod.rs and shell pipeline.rs have 845, 781, 748 and 826 lines. Recount at implementation and apply the repository’s module-size rule before extending them.

### Cross-reader closeout

Use the source-ID and closing-child table in the umbrella. For each row assigned to 3c.3 attach the Text, Table and Multicol records it calls for. Check actual grammar calls, accepted categories, direct/substituted results, placement of tests, scope and exact-head landing gates. Text contributes root/rem, generated-child and numeric-category controls; Table contributes axis inheritance and separated/collapsed cell gaps. Multicol contributes both shorthand paths, rule phases, width-to-count cases and pinned WPT results. Record plan evidence separately from execution evidence, which becomes available when the implementations land. Hand the three finite fixture sets to N for arithmetic replay.

For R2 (df8f8336) F1/M9/M15 use an 800×400 CSS px viewport with matching large viewport, 32px root font, 20px element font and an 80px containing inline size. Run each row with the large units and their default-unit equivalents, directly and through var in the receiving declaration. Save observed values and public outputs for N’s replay.

| Reader | Input | Expected observation |
|---|---|---|
| Text | letter-spacing:2lvw and word-spacing:2lvh, then 2vw and 2vh | Both ordinary and registered style read back 16px and 8px. |
| Table | border-spacing:2lvw 2lvh, then 2vw 2vh | The computed pair and separated column/row gaps are 16/8px. |
| Multicol | column-width:2lvw and a solid rule of 2lvh, then 2vw and 2vh | At 1 dppx with auto count and zero gap, computed width 16px selects five columns in 80px. For the drawing control set a 4px gap: four columns fit, the rule is 8 CSS px wide and its rectangle is centered on a gap between populated columns. |
