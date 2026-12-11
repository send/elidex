# Normalize rotation axes at conversion and sampling

Implementation PR 2 under the [matrix and rotation umbrella](2026-12-css-transform-matrix-rotation-interpolation.md). The umbrella's coverage map gives the governing sections and its acceptance section defines numerical comparisons.

Consume the matrix-pair operation from PR 1 for incompatible directions. In transform_math share one normalization operation between rotate_3d_4x4 and the animation primitive comparison. For finite input, divide components by their largest absolute magnitude before computing the unit vector. This avoids overflow and underflow. A zero maximum identifies the null direction. Keep the existing guard for nonfinite input. Apply the angle and normalized-direction branches in the umbrella to the complete rotation family.

For `rotate3d(1e-12,0,0,90deg)`, exact endpoint conversion must map the Y basis to positive Z. At both endpoints of a constant pair the zero-axis control must leave Y fixed. Inspect both the typed sample and its actual matrix through the shared converter. Exercise very large and tiny proportional directions and the two nonzero unequal-axis quarter-turns with the independent quaternion oracle. Deliver the normalized primitive converter and its tests to PR 3, which exercises the actual list suffix route.
