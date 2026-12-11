# Interpolate CSS transform matrices and rotation axes

PM 1748 assigns L1 `#11-css-transform-matrix-rotation-interpolation`, following the [weighted interpolation plan](2026-12-css-anim-weighted-numeric-interpolation.md). Base is `341a8359`. This umbrella separates three intersections between primitive selection, matrix dimensionality and pair eligibility.

| Implementation order and per-PR plan | Intersection and handoff |
|---|---|
| 1. [Explicit matrix endpoints](2026-12-css-transform-matrix-endpoints.md) | The original endpoint's invertibility and dimensionality determine whether a matrix sample exists. Keyframes and transition detection consume the same eligibility result. |
| 2. [Rotation axes](2026-12-css-transform-rotation-axes.md) | The shared normalization used by matrix conversion and primitive comparison determines which rotations need PR 1's matrix operation. |
| 3. [List pairing](2026-12-css-transform-primitive-list-pairing.md) | Primitive compatibility determines the first matrix suffix. Its outcome applies to the entire property. Reuse the two earlier operations. |

Review the umbrella first. Submit each linked plan for independent review against its actual base before implementing it. Independently full-review and land each implementation in table order. Close the slot after PR 3. X35 PR-2 landing gives visibility slice 2 priority at the next handoff.

## Failure at the sampling boundary

Give an element a one-second linear transition between the identity matrix and `matrix(0,1,-1,0,0,0)`. Halfway through, the image of (1,0) should be (√½,√½). The coefficient loop in elidex-css-anim's interpolate.rs yields (½,½), shrinking the element. Its Matrix3d loop makes the same error for an X-axis quarter-turn. The Rotate3d arm weights raw axes and angles independently, even for two distinct axes with nonzero angles.

## Ownership and algorithm

CSS post-multiplication of an accumulated matrix A by a factor F means A·F on column vectors. CSS arrays store columns consecutively, while `mul_4x4` indexes its operands by row. The stored product therefore satisfies (A·F)ᵀ = Fᵀ·Aᵀ. With this helper, compute `acc = mul_4x4(&factor, &acc)` for each CSS post-multiplication, both in PR 1 recomposition and in PR 3 suffix composition.

Keep selection of CSS primitives and discrete animation behavior in elidex-css-anim. Put matrix classification, decomposition, interpolation and recomposition in elidex-plugin's existing transform_math module. Use its column-major layout, multiplication and function conversion. Keep intermediate arithmetic in binary64 and use the shared weighted_sum for scalar components. The sampled value travels through the existing transform list on computed style. No per-element storage is required.

1. Route matrix pairs through one matrix interpolation entry point, including mixed matrix/matrix3d and the matrices produced by a rotation pair. Select 2D when both matrices have the 2D affine form, even if authored with matrix3d. Otherwise preserve all sixteen coefficients through the 3D algorithm. Update the current list matrix fallback to use this entry point before any projection. For a list with matching prefix functions, preserve their independent interpolation and compose only the suffix at the first incompatible pair. Pad a shorter list with the corresponding identity functions, including the empty list for none. Exercise derived rotation primitives by conversion to their common primitive. Reference-box resolution and the CSS perspective() conversion belong to the [reference-box plan](2026-11-transform-reference-box.md).
2. For two 2D matrices, audit the existing decompose.rs helpers against all three steps of §11.2. Preserve the residual linear components, reflection sign reconciliation and angle adjustment prescribed there. A shear or reflection exposes errors that an isolated rotation cannot. Keep one implementation for matched matrices and the list suffix.
3. For a 3D pair normalize by the homogeneous bottom-right coefficient, isolate perspective with the inverse transpose, extract translation, scales and shears, correct handedness and extract the rotation quaternion. Interpolate the quaternion using §13.1.2, including its clamped dot product and coincident/antipodal case. Recompose in perspective, translation, rotation, shear and scale order. Validate signs, indices and multiplication order with transformed basis vectors. Preserve finite nonzero scales below the current ZERO_EPSILON where decomposition exists. Test overshooting easing on a well-conditioned pair.
4. Normalize rotation directions before comparison. Equal directions retain authored angle interpolation, including multiple turns. When exactly one angle is zero, use the other rotation's axis. Both zero angles use the positive Z axis. A null direction represents the identity rotation. Different normalized directions with both angles nonzero enter the shared matrix path. Replace the existing rotate3d comment with the section and its branch conditions.
5. Propagate decomposition failure to the combination of the whole property value. For keyframes with a singular endpoint, sample the appropriate endpoint discretely around eased ½. Check ordinary transition eligibility for that pair before starting a transition. A singular intermediate matrix between eligible endpoints is a separate rendering case. Preserve that sample for the rendering consumer. Retain exact endpoint transforms and validate after matrix conversion where the CSS representation can differ.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Transforms 1 §9 | Pair transform lists in order | none, padding, compatible prefix, first incompatible suffix | interpolate_transform_lists | all list shapes | authored keyframes and restyles |
| CSS Transforms 1 §7.2 and CSS Transforms 2 §§12.2–12.3, 14 | Select primitive | translate, scale, rotation derivatives, matrix pair, tiny and null axes, zero angles | shared axis normalization, interpolate_function and list pairing | 2D and 3D derivatives | parsed transform functions |
| CSS Transforms 1 §§11–11.2.3 | Classify and combine affine matrices | scale sign, rotation wrap, residual components, singular endpoint | transform_math and discrete consumer | 2D stages | matrix or affine matrix3d |
| CSS Transforms 1 §11 and CSS Transforms 2 §§13–13.1.3 | Validate original endpoints, decompose, combine and recompose | full 4×4 singularity, independent decomposition failure, perspective, skew, scale, translation, quaternion | shared matrix pair operation | all five components | matrix3d or rotation conversion |
| CSS Transitions 1 §3, Web Animations 1 §5.2 | Consume a non-interpolable pair | normal transition eligibility and discrete keyframe switch | detection and sampling | both consumers | restyle or registered keyframes |

Section anchors for the algorithms were checked with webref at the planning base. [List interpolation](https://drafts.csswg.org/css-transforms-1/#interpolation-of-transforms) · [2D matrices](https://drafts.csswg.org/css-transforms-1/#matrix-interpolation) · [3D matrices](https://drafts.csswg.org/css-transforms-2/#matrix-interpolation) · [Primitive dispatch](https://drafts.csswg.org/css-transforms-2/#interpolation-of-transform-functions).

## Acceptance

Record red at base and green at the implementation head for the CSS transition above and a registered keyframe pair rotating 90° about X and Y respectively. For the latter, the midpoint quaternion in (x,y,z,w) order is (1,1,0,2)/√6. Apply it to basis vectors to derive expected values independently of production decomposition. Check a genuine 3D identity-to-quarter-turn and the equivalent affine matrix3d spelling. Verify endpoints, quarter progress, midpoint and reversed inputs. Use absolute error at zero and a stated floating-point tolerance for basis vector coordinates (1e−12 for these unit-scale binary64 fixtures).

Cover proportional and opposite axes, a zero angle on either side, both angles zero, a zero-length axis, and a same-axis full spin. Include translation with shear and unequal scales, a reflection, a perspective term, a 2D/3D mixed pair, a matching multi-turn prefix before an incompatible suffix, and a singular endpoint on either side. Derive expected matrices from independently specified factors. Round-tripping with the production decomposition alone cannot detect matching sign errors. Keep #957's pure translations as controls. Run touched-crate tests, downstream shell sampling tests, Clippy and Stage 2 at the independently reviewed implementation head.
