# Interpolate explicit matrix endpoints

Implementation PR 1 under the [matrix and rotation umbrella](2026-12-css-transform-matrix-rotation-interpolation.md). The umbrella's coverage map gives the governing sections and its acceptance section defines numerical comparisons.

Take a single explicit matrix pair through sampling and transition eligibility. Start with homogeneous lifting for matrix(), classify using both actual matrices, and dispatch to the 2D or 3D algorithm in the umbrella. A mixed matrix()/matrix3d() single pair also reaches this entry. Keep conversion of arbitrary list suffixes for PR 3.

Check invertibility of **each original matrix** before stripping perspective or projecting. Also check the decomposition algorithm's own preconditions. Use a scale-aware, pivoted rank check or equivalent technique that handles an exactly duplicate column and invertible tiny diagonal scales without a fixed absolute determinant threshold. Return an explicit non-interpolable pair result to both callers. A valid pair can still produce a singular intermediate sample.

Use the CSS column order fixture `matrix3d(1,0,0,1, 0,1,0,0, 0,0,1,0, 1,0,0,1)`. Columns one and four coincide, although the bottom-right coefficient and determinant after clearing perspective both equal one. Pair with identity in both orders. Through registered keyframes, assert the complete source transform just below eased ½ and the complete destination at ½. Through ordinary restyle, assert the destination immediately, no transition instance and no transitionrun event. Contrast with nonsingular matrix endpoints whose midpoint scale is zero.

For each CSS post-multiplication in 3D recomposition, use `mul_4x4(&factor, &acc)` under the umbrella's array convention. Test with a 3D translation along Z followed by nonuniform scale: for endpoints Tz(8)·Sz(2) and identity, the halfway transform sends z=0 to 4 and z=2 to 7. Derive these from the sampled translation 4 and scale 1.5 independently of the multiplication helper.

Record red/green for the 2D and 3D quarter-turn examples, including the mixed affine spelling. Exercise the reflection, residual shear, perspective, quaternion, extrapolation and endpoint controls specified in the umbrella. Deliver the shared matrix-pair operation, its failure contract and both production consumers to PR 2.
