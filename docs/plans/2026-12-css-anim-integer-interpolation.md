# Preserve integer endpoints and samples for order and z-index

**Edge-dense assessment.** The arithmetic is canonical. Two invariants intersect: retain the exact supported signed integer through value transport, and round the real-valued sample once when producing an integer. Parsing, CSSOM projection and applying the sample are checkpoints of the first invariant. This per-PR facet of the [numeric interpolation plan](2026-12-css-anim-weighted-numeric-interpolation.md) closes `#11-css-anim-integer-interpolation-through-f32`.

## Reproduce on cd76c236

Transition order from 16,777,216 to 16,777,218 over one second with linear easing. At half a second the computed integer must be 16,777,217. Both endpoints and their mean fit in binary64. Storing the sample in Number(f32) changes the odd midpoint to 16,777,216. Independently start with an authored odd endpoint and sample it exactly: this exposes loss before interpolation, even if the sample conversion is repaired.

## Representation and ownership

Carry the signed i32 used by ComputedStyle through a typed integer variant of CssValue. Stylesheets and registered keyframes enter the builtin declaration parser, where order and z-index share the integer helper and z-index also accepts auto. Keep its Vec<Declaration> return type and change the enclosed value for these properties. Share the integer-literal reader with the flex handler's direct order parser. The box handler resolves and projects z-index; its parse entry returns an empty declaration list for this property. Read the tokenizer's integer payload, check both i32 limits and odd integers above the binary32 precision boundary, and reject fractional literal tokens. Audit other helper callers to preserve each grammar and representation.

Migrate initial values, cascade winners (including inherit and substituted declarations), flex and box handler resolution, get_computed, serialization, keyframe endpoints, transition capture and animation application in the same change. In particular inspect elidex-style's resolve/flex.rs and resolve/box_model/mod.rs alongside elidex-css-flex and elidex-css-box. Store and read the existing order and optional z_index fields directly. Audit exhaustive CssValue matches and raw-keyframe parsing. Ensure integer CSSOM readback prints exact decimal digits and the typed value survives any serialization boundary used by the selected paths.

At the integer interpolation branch, convert each i32 losslessly to f64, call the shared weighted_sum from #957, round to nearest with exact half toward positive infinity, then convert to the supported integer range with saturation at its limits. Preserve precision immediately below half; adding 0.5 before flooring can erase the distinction. For keyframes apply the selected auto as None. For a normal transition check the actual pair for transitionability at detection, before creating an instance. On retarget, compare the running sample with the new computed value and cancel if the pair is non-transitionable. Integer pairs remain eligible under the ordinary start conditions. Update existing synthetic integer tests to exercise the typed path. Ordinary Number values continue to carry fractional results.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| css-values-4 §5.2 | interpret an integer | signed integer token, fractional token | declaration and handler parsing | both properties and the auto alternative | stylesheet, style attribute, substitution |
| css-values-4 §5.2.1 | compute and combine integers | integer endpoints, interior and extrapolated progress | computed projection and shared weighted sum | keyframes and transitions | authored or underlying endpoints |
| css-values-4 §5.2 | round integer result | below half, half, above half for either sign | scalar result to i32 | both signs and supported limits | eased progress |
| css-animations-1 §3 | supply omitted keyframe endpoint | missing from or to | shell captures underlying computed integer for the keyframe index | both properties, implicit endpoint control | registered stylesheet rule |
| web-animations-1 §5.3.4 | complete endpoints and apply interval steps 7–9 | underlying value, normalized and eased interval | keyframe index to sampled style | explicit and implicit | authored keyframes |
| web-animations-1 §5.2 | combine mismatched computed types discretely | auto/integer in either direction, switch at eased ½ | keyframe sampler and z-index application | both orders | z-index keyframes |
| css-transitions-1 §3 | compare before/after values and check pair eligibility | distinct adjacent integers, discrete pair, running integer retargeted to auto | style change, detection, cancellation and events | start, suppress, cancel | authored restyle |
| css-transitions-1 §4 | apply running sampled value | eligible integer pair | computed style | both properties | timed style read |
| css-transitions-2 §2.5 | use transition-behavior | initial normal excludes discrete pairs; explicit allow-discrete extends eligibility | normal start contract for this PR | explicit opt-in is a distinct feature | transition declaration |

Breadth is five specifications and nine rows. The i32 bounds describe engine storage. CSS Values defines the real-space weighted sum and nearest-integer rounding. [CSS Values 4 §§5.2–5.2.1](https://drafts.csswg.org/css-values-4/#combine-integers) The extra rows describe existing consumers of the same typed value. Keep these checks together so a correct sampler cannot mask an incorrect comparison or endpoint capture.

## Acceptance and frame contract

Record red and green at computed style for the historical midpoint and an authored odd endpoint. Test both properties through transition and registered keyframes. Cover ±16,777,217, i32 extrema, negative ties, both neighbours of a small half, overshoot beyond the representable limits, auto in both endpoint orders, CSS-wide inheritance and a valid substituted integer. Include a noninteger property control and inspect the output bits of the opacity regression from #957. Run touched-crate tests and Clippy, then Stage 2 at the reviewed head.

| Production acceptance case | Required observation |
|---|---|
| For each property, set the underlying value to 16777217 and register a to-only rule ending at 16777219. Sample at the start. | Shell capture and implicit-from completion return computed 16777217. Base projects 16777216. |
| Restyle each property from 16777216 to 16777217 with a 1 s linear transition. | Detect a new running transition and observe computed 16777217 at ½ s. Base collapses the pair before the sampler. Exercise actual style-change detection. |
| Register linear z-index keyframes auto → integer and integer → auto. | At the predecessor of ½ observe the start value, and at ½ observe the end value, including auto readback. |
| Restyle z-index in each of those directions with normal transition behavior. | Observe the new computed value immediately, zero new transition instances, and zero transitionrun and transitionstart events after event delivery. |
| Retarget a running integer z-index transition to auto while its current sample is an integer. | Cancel the existing instance, deliver its cancellation, expose auto immediately and emit no run/start for a replacement. |

Apply dependency-order.md v45 when handing the value to later frame stages. Consumers compare the actual typed input they read on this frame, including changes between adjacent large integers. A stage can skip only when all its inputs are unchanged. Sampling an integer introduces no separate frame-kind or writer-based scheduling rule. The slice 5 and time-only frame gate plans own the per-stage input inventories agreed with Layout.
