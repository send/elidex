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
| Premultiplied RGBA and matching transform functions | Weight prepared scalar components and preserve their output conversions. For the Matrix and Matrix3d coefficient loops and the Rotate3d local closure, migrate the scalar arithmetic only. The coverage map limits which inputs can establish transform correctness. |
| `elidex-plugin/src/transform_math/decompose.rs`, mismatched transform lists | Use the same scalar calculation for translation, scales and skew. Preserve rotation's shortest-path choice and interpolate its adjusted endpoints. Verify the crossing of ±π independently of the plain scalar cases. Decomposition and recomposition retain their own algorithms. |
| `engine/keyframe_index.rs` and `instance.rs` | Observe both existing callers through sampled output. Keep easing, interval normalization, phase selection and entity ownership in their current layers. |

Before implementation, inventory scalar difference formulas in these two crates, including inlined expressions in transform variants. Classify each by its operands: endpoint interpolation belongs to this change, while a timing polynomial or coordinate conversion has its own algorithm. Keep one implementation of the weighted operation and retain the existing component-specific conversions.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| css-values-4 §3 | use eased progress | below zero, inside [0,1], above one | shared weighted sum | all three ranges | authored timing function |
| css-values-4 §5.3.1 | combine endpoint numbers | endpoints, equal values, interpolation and extrapolation | scalar arithmetic in the property and transform adapters | all weighted operands, including prepared color channels | keyframes and changed computed values |
| css-values-4 §5.2.1 and §5.2 | combine, then round | either side of a tie and exact tie toward positive infinity | Number arm for order and z-index | both properties; exact integer transport has its own slot | integer declarations |
| web-animations-1 §5.3.4 | selected interval, final steps 7–9 | normalize, apply start keyframe easing, dispatch by property type | keyframe_index passes eased progress to interpolate; transition current_value supplies its eased progress independently | both production callers | keyframe offsets, property values and timing functions |
| css-transforms-1 §11 | decompose, interpolate components, recompose | translation, rotation, scale and skew | decompose.rs and 2D matrix output | all four components | matrix endpoints or mismatched functions |
| css-transforms-2 §14 | choose numeric or matrix interpolation | ordinary primitives; matrix, matrix3d, perspective; rotate3d axis and angle branches | interpolate_function | all special dispatch branches audited below | transform list on either endpoint |

**Breadth:** four modules, six rows. Keep one arithmetic PR. The two transform modules constrain the existing adapters and the choice of oracle. Changes to transform algorithm selection are separately owned.

**Manual specification check.** Verified the section bodies with webref. CSS Values defines extrapolation and weighted operands. Web Animations hands transformed interval distance to the property's interpolation procedure. CSS Transforms defines interpolation in decomposed space for matrices. Binary64 evaluation order and final binary32 tolerance come from PM 1626 and PM 1623.

For matrix() and matrix3d(), translations along one axis give the same result with decomposition and coefficient weighting. Exercise both loops on these inputs, with the remaining identity coefficients preserved. For general matrices, derive expectations by decomposition and recomposition. For example, halfway from identity to a quarter-turn gives a 45° rotation and preserves unit length. The existing coefficient loops violate this invariant. For rotate3d(), normalized axes and the zero-angle cases determine the numerical angle branch; unequal normalized axes with both angles nonzero require matrix interpolation. The current closure weights raw axis coordinates. Use equal unit axes for this PR's scalar rotation test. General matrix rotation and unequal-axis rotate3d are a proposed follow-up slot, `#11-css-transform-matrix-rotation-interpolation`, for L1 to confirm with PM. At planning base `08c066d8`, `crates/css/elidex-css-anim/src/interpolate.rs:355–357` interpolates raw rotate3d axes, and lines 390 and 397 interpolate matrix() and matrix3d() coefficients respectively. Its regression tests should use the rotation invariant above and a decomposed 3D rotation reference. Perspective matrix conversion already belongs to [the transform reference-box plan](2026-11-transform-reference-box.md#1-from-a-declaration-to-the-matrix).

## Why integer transport has a separate PR

The order probe asks for 16,777,217 halfway from 16,777,216 to 16,777,218. Both formulas give the exact halfway value in binary64. The loss occurs when the Number arm stores the rounded integer in `CssValue::Number(f32)`. Integer endpoints can also lose bits before sampling: the flex handler's `get_computed("order", …)` casts the computed integer to binary32. Thus the two slots share the scalar operation, but repairing that operation only once still leaves an independent representation defect. CSS specifies rounding the real-valued interpolation result to the nearest integer. [CSS Values 4 §5.2.1](https://drafts.csswg.org/css-values-4/#combine-integers)

Keep `#11-css-anim-integer-interpolation-through-f32` open for the authored and computed endpoints, sampled value, and application of exact integers for order and z-index, including the keyword alternative. Its plan must trace the property handlers and animation application together. The integer path must pass its losslessly converted endpoints to this PR's binary64 function. The C1c typed scalar entry point used by the flex-used-basis and box-lengths plans must delegate its weighted sum to that same function. Keep existing small positive and negative integer tie controls in this PR; the large-order probe remains assigned to the integer slot.

## Acceptance

1. Record the failing linear-opacity probe on the base and the passing result after the fix. Exercise an actual keyframe sample and a transition sample applied to computed style. Assert the exact binary32 result for this regression. Use powers of two and a predecessor constructed from bits so a decimal parser or wall clock cannot change the test.
2. Table-test progress 0, 1, their inner neighbours, ½, and representative negative and greater-than-one progress. Include ascending and descending values, equal values, opposite signs near cancellation, a small nonzero endpoint, subnormal binary32 output and large finite endpoints. For extrapolation include a representable result and an unrepresentable final binary32 result that exercises the adapter's fallback. Check earlier PM 1626 midpoint and integer tie controls.
3. Derive expected scalar outputs outside the production helper using binary64 rounding after each specified operation. Use exact dyadic arithmetic as an additional check when an implementation takes an exact shortcut. Compare binary64 before property conversion; assert public output in its own representation. Keep length units and percentage tags, premultiplied color channels, pure-translation Matrix and Matrix3d outputs and decomposed transform controls observable. Include a shortest-path rotation control and use tolerances appropriate to recomposition only at the matrix output.
4. After allocation of the cargo slot, run affected plugin and CSS animation tests with all features, then the production consumer tests and Clippy on touched crates. Record the base and fixed probe logs at the implementation head and send it for independent review before Stage 2.
