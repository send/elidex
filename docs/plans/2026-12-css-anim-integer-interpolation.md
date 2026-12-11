# Preserve integer endpoints and samples for order and z-index

**Edge-dense assessment.** The arithmetic is canonical. Two invariants intersect: retain the exact supported signed integer through value transport, and round the real-valued sample once when producing an integer. Parsing, CSSOM projection and applying the sample are checkpoints of the first invariant. This per-PR facet of the [numeric interpolation plan](2026-12-css-anim-weighted-numeric-interpolation.md) closes `#11-css-anim-integer-interpolation-through-f32`.

## Reproduce on cd76c236

Transition order from 16,777,216 to 16,777,218 over one second with linear easing. At half a second the computed integer must be 16,777,217. Both endpoints and their mean fit in binary64. Storing the sample in Number(f32) changes the odd midpoint to 16,777,216. Independently start with an authored odd endpoint and sample it exactly: this exposes loss before interpolation, even if the sample conversion is repaired.

## Representation and ownership

Carry the signed i32 used by ComputedStyle through a typed integer variant of CssValue. Read the integer token payload in both the declaration parser and flex/box property handlers. Check the actual tokenizer's integer payload at both i32 limits and above the binary32 precision boundary before relying on it. Reject fractional number tokens for an integer literal. Keep z-index's auto alternative distinct. Audit every caller of the declaration integer helper before changing its return type so unrelated integer grammars preserve their accepted syntax and representation.

Migrate initial values, cascade winners (including inherit and substituted declarations), flex and box handler resolution, get_computed, serialization, keyframe endpoints, transition capture and animation application in the same change. In particular inspect elidex-style's resolve/flex.rs and resolve/box_model/mod.rs alongside elidex-css-flex and elidex-css-box. Store and read the existing order and optional z_index fields directly. Audit exhaustive CssValue matches and raw-keyframe parsing. Ensure integer CSSOM readback prints exact decimal digits and the typed value survives any serialization boundary used by the selected paths.

At the integer interpolation branch, convert each i32 losslessly to f64, call the shared weighted_sum from #957, round to nearest with exact half toward positive infinity, then convert to the supported integer range with saturation at its limits. Preserve precision immediately below half; adding 0.5 before flooring can erase the distinction. Keep the property-defined discrete handling of auto/integer combinations and apply the selected auto as None. Update existing synthetic integer tests to exercise the typed path. Ordinary Number values continue to carry fractional results.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| css-values-4 §5.2 | interpret an integer | signed integer token, fractional token | declaration and handler parsing | both properties and the auto alternative | stylesheet, style attribute, substitution |
| css-values-4 §5.2.1 | compute and combine integers | integer endpoints, interior and extrapolated progress | computed projection and shared weighted sum | keyframes and transitions | authored or underlying endpoints |
| css-values-4 §5.2 | round integer result | below half, half, above half for either sign | scalar result to i32 | both signs and supported limits | eased progress |

Breadth is one specification and three rows. The i32 bounds describe engine storage. CSS Values defines the real-space weighted sum and nearest-integer rounding. [CSS Values 4 §§5.2–5.2.1](https://drafts.csswg.org/css-values-4/#combine-integers)

## Acceptance and frame contract

Record red and green at computed style for the historical midpoint and an authored odd endpoint. Test both properties through transition and registered keyframes. Cover ±16,777,217, i32 extrema, negative ties, both neighbours of a small half, overshoot beyond the representable limits, auto in both endpoint orders, CSS-wide inheritance and a valid substituted integer. Include a noninteger property control and inspect the output bits of the opacity regression from #957. Run touched-crate tests and Clippy, then Stage 2 at the reviewed head.

Apply dependency-order.md v45 when handing the value to later frame stages. Consumers compare the actual typed input they read on this frame, including changes between adjacent large integers. A stage can skip only when all its inputs are unchanged. Sampling an integer introduces no separate frame-kind or writer-based scheduling rule. The slice 5 and time-only frame gate plans own the per-stage input inventories agreed with Layout.
