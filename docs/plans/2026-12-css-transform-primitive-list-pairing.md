# Preserve compatible prefixes before a matrix suffix

Implementation PR 3 under the [matrix and rotation umbrella](2026-12-css-transform-matrix-rotation-interpolation.md). The umbrella's coverage map gives the governing sections and its acceptance section defines numerical comparisons.

Traverse both lists in order, padding with the corresponding identity functions. At each position try same-function rules, then common primitive conversion. Use 2D translate/scale for 2D derivatives and translate3d/scale3d for a pair involving a 3D derivative. Fill missing translation coordinates with zero and missing scales with one. Use PR 2's rotation conversion for the rotate family. Cover every supported TransformFunction variant in the dispatch inventory; skewX and skewY do not share a primitive under the cited tables. At the first incompatible pair multiply each remaining suffix in list order, then use PR 1's matrix operation. A failed suffix makes the entire property pair discrete for keyframes and ineligible for ordinary transitions.

Walk the suffix in authored order and post-multiply each function into the accumulator with `acc = mul_4x4(&function_matrix, &acc)`. For a linear transition from `scale(2) translateX(10px)` to `rotate(0deg)`, the first pair forces suffix conversion. Assert that the sampled matrix maps the origin to x=20px at the start, x=10px halfway, and x=0px at the end. With the two source functions exchanged, the corresponding x values are 10px, 5px and 0px. Read the resulting translation at index 12 of the CSS 4×4 matrix (index 4 of its 2D affine form). [CSS Transforms 1 §9](https://drafts.csswg.org/css-transforms-1/#interpolation-of-transforms)

At ¼ progress from `translateX(0px) rotate(0deg)` to `translateY(0px) rotate(720deg)`, the X basis must point towards negative X. Repeat with scaleX(1)/scaleY(1), and with a 2D/3D derivative pair. An accidental suffix conversion at the first position loses the two turns. Add tests for padding and a genuinely incompatible pair after the multi-turn prefix.

Exercise `translateX(0px) rotate3d(1e-12,0,0,90deg)` versus `scale(1) rotate3d(1e-12,0,0,90deg)`. The first functions force suffix conversion, and at ½ the Y basis must still map to positive Z. Replace both axes with (0,0,0) and assert Y stays fixed. Carry PR 1's duplicate-column fixture through a suffix behind a varying compatible prefix to verify the whole-property failure contract. Close PM 1748 once the independent implementation gate and production controls pass.

## Ordinary rendering and the first animated frame

Use one ordered 4×4 function-list product in transform_math for the authored list and the interpolation suffix. Feed it the applicable reference size at each caller. If the reference-box product has landed, reuse it and verify its argument order. If PR 3 lands first, extract the product from compute_transform, correct its CSS post-multiplication order there and route the suffix through it in the same PR. The reference-box work then reuses that product for its geometry-dependent consumers. Apply the element origin and parent perspective outside the function-list product. The display-list builder and hit tester continue to obtain their transform through compute_element_transform. [Reference-box plan, §1](2026-11-transform-reference-box.md) · [CSS Transforms 1 §2](https://drafts.csswg.org/css-transforms-1/#transform-rendering)

Place a solid 2×2px target at (0,0) with transform-origin at (0,0). Start with the scale-then-translate example above. Paint and hit-test the static frame, then restyle to rotate(0deg) and sample the one-second linear transition at progress 0, 1/1024 and ½. The painted left edge must be at x=20, 20, 20−20/1024 and 10px respectively, allowing raster quantization only when reading pixels. At y=1, (21,1) must paint and hit the target on the first three frames while (11,1) misses it; at halfway (11,1) must paint and hit while (21,1) misses. Compare the display-list transform before rasterization for the fractional edge. This crosses the authored-list and sampled-matrix paths and detects a jump even if the sampler's own coefficients pass.

## Acceptance cells for independent review

Paths are relative to docs/plans. Each row identifies the plan requirement and the evidence its implementation must produce.

| Earlier finding | Plan file and line | Acceptance cell |
|---|---|---|
| Original 4×4 invertibility | 2026-12-css-transform-matrix-endpoints.md:7 and :9 | Duplicate columns with invertible perspective-cleared matrix. Both endpoint orders switch discretely at ½ in keyframes and start zero ordinary transitions. |
| Common primitives | 2026-12-css-transform-primitive-list-pairing.md:5 and :9 | translateX/Y and scaleX/Y before a 720° rotation retain the 180° quarter-progress sample. Include a mixed 2D/3D derivative pair. |
| Tiny and null rotation axes | 2026-12-css-transform-rotation-axes.md:5 and :7, 2026-12-css-transform-primitive-list-pairing.md:11 | With a 90° rotation, the tiny X axis maps Y to Z and a null axis leaves Y fixed, both at the endpoints and halfway through incompatible suffixes. |
| Independent PR boundaries | 2026-12-css-transform-matrix-rotation-interpolation.md:7–11 | PR 1 delivers matrix eligibility to both consumers, PR 2 delivers normalized rotation conversion, PR 3 consumes both in list pairing. Each plan passes independent review at its own base and each implementation lands separately in that order. |
