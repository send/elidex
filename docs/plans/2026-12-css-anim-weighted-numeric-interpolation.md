# Weighted interpolation of CSS animation values

**Edge-dense assessment.** This PR has a canonical algorithm and two intersecting decisions: how to combine two scalar endpoints at eased progress, and where to convert the result to its destination representation. Keyframes and transitions already call the same interpolator. Transform decomposition, easing, property dispatch and storage already determine its inputs and outputs. This is one per-PR plan for `#11-css-anim-weighted-numeric-interpolation` (PM 1627).

## Reproduction and contract

Animate opacity linearly from 1 to 2⁻⁵⁴ over one second. Sample at the binary64 predecessor of 1 second (1 − 2⁻⁵³). The current difference formula loses the small endpoint when subtracting 1. Its output is 2⁻⁵³. The weighted calculation gives 3 × 2⁻⁵⁴ at the opacity output. Both outputs are exactly representable as binary32. The earlier gate observed the defect on the merge base as well. Repeat the production sample on this PR's own base, `08c066d8`, before changing the implementation.

CSS Values 4 defines numeric interpolation as the sum of two weighted endpoints. For finite supported inputs, take eased progress as binary64, compute the complement, the two products and their sum in binary64, then perform the property's output conversion. Apply the PM 1626 per-operation reference and PM 1623 final binary32 allowance of one ulp. Exact endpoints and equal finite endpoints can return the endpoint directly, including during extrapolation for equal values. Allow eased progress outside the unit interval. Preserve the existing output policy for unrepresentable values and the PM 1625 timing domain. [CSS Values 4 §5.3.1](https://drafts.csswg.org/css-values-4/#combine-numbers)

## Implementation boundary

Put the pure binary64 weighted-sum function in the lower-level `elidex-plugin` crate, already used by both transform math and `elidex-css-anim`. Replace the following scalar calculations together. The function receives the endpoints and progress and returns the value before quantization.

| Current path | Change and observations to preserve |
| --- | --- |
| `elidex-css-anim/src/interpolate.rs`, Number, Length, Percentage, Time | Route `lerp64` and the binary32 output adapter through the shared function. Finite fallback, same-unit dispatch, integer tie handling and property clamping stay at their current boundaries. |
| Premultiplied RGBA and matching transform functions | Use the shared sum on the already prepared components. Preserve alpha handling, channel quantization, units and discrete dispatch. Cover the direct component loops for Matrix and Matrix3d as well as the adapters for simple functions. |
| `elidex-plugin/src/transform_math/decompose.rs`, mismatched transform lists | Use the same scalar calculation for translation, scales and skew. Preserve rotation's shortest-path choice and interpolate its adjusted endpoints. Verify the crossing of ±π independently of the plain scalar cases. Decomposition and recomposition retain their own algorithms. |
| `engine/keyframe_index.rs` and `instance.rs` | Observe both existing callers through sampled output. Keep easing, interval normalization, phase selection and entity ownership in their current layers. |

Before implementation, inventory scalar difference formulas in these two crates, including inlined expressions in transform variants. Classify each by its operands: endpoint interpolation belongs to this change, while a timing polynomial or coordinate conversion has its own algorithm. Keep one implementation of the weighted operation and retain the existing component-specific conversions.

## Why integer transport has a separate PR

The order probe asks for 16,777,217 halfway from 16,777,216 to 16,777,218. Both formulas give the exact halfway value in binary64. The loss occurs when the Number arm stores the rounded integer in `CssValue::Number(f32)`. Integer endpoints can also lose bits before sampling: the flex handler's `get_computed("order", …)` casts the computed integer to binary32. Thus the two slots share the scalar operation, but repairing that operation only once still leaves an independent representation defect. CSS specifies rounding the real-valued interpolation result to the nearest integer. [CSS Values 4 §5.2.1](https://drafts.csswg.org/css-values-4/#combine-integers)

Keep `#11-css-anim-integer-interpolation-through-f32` open for the authored and computed endpoints, sampled value, and application of exact integers for order and z-index, including the keyword alternative. Its plan must trace the property handlers and animation application together. It can reuse this PR's binary64 function with losslessly converted integer inputs. Keep existing small positive and negative integer tie controls in this PR; the large-order probe remains assigned to the integer slot.

## Acceptance

1. Record the failing linear-opacity probe on the base and the passing result after the fix. Exercise an actual keyframe sample and a transition sample applied to computed style. Assert the exact binary32 result for this regression. Use powers of two and a predecessor constructed from bits so a decimal parser or wall clock cannot change the test.
2. Table-test progress 0, 1, their inner neighbours, ½, and representative negative and greater-than-one progress. Include ascending and descending values, equal values, opposite signs near cancellation, a small nonzero endpoint, subnormal binary32 output and large finite endpoints. For extrapolation include a representable result and an unrepresentable final binary32 result that exercises the adapter's fallback. Check earlier PM 1626 midpoint and integer tie controls.
3. Derive expected scalar outputs outside the production helper using binary64 rounding after each specified operation. Use exact dyadic arithmetic as an additional check when an implementation takes an exact shortcut. Compare binary64 before property conversion; assert public output in its own representation. Keep length units and percentage tags, premultiplied color channels, matching matrix components and decomposed transform controls observable. Include a shortest-path rotation control and use tolerances appropriate to recomposition only at the matrix output.
4. After allocation of the cargo slot, run affected plugin and CSS animation tests with all features, then the production consumer tests and Clippy on touched crates. Record the base and fixed probe logs at the implementation head and send it for independent review before Stage 2.
