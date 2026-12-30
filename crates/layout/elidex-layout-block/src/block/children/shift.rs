//! Descendant shifting utilities for block layout.

use elidex_ecs::{ColumnFlowSlice, EcsDom, Entity, InlineFlow, InlineFlowLine};
use elidex_plugin::{InlineClientRects, LayoutBox, Vector, WritingModeContext};

use super::super::is_block_level;

/// Shift all block-level children along the block axis by `delta`,
/// iteratively including descendants.
///
/// Writing-mode-aware: shifts Y in `horizontal-tb`, X in vertical modes.
/// Used after parent-child margin collapse to reposition children that were
/// laid out before the collapse was detected.
///
/// `is_probe`: see `shift_descendants_inner`.
pub(in crate::block) fn shift_block_children(
    dom: &mut EcsDom,
    children: &[Entity],
    delta: f32,
    wm: WritingModeContext,
    is_probe: bool,
) {
    if delta.abs() < f32::EPSILON {
        return;
    }
    let v = wm.block_vector(delta);
    shift_descendants_inner(dom, children, v, true, is_probe);
}

/// Shift descendants by (dx, dy), used to reposition float/positioned contents
/// after placement, and as the canonical ancestor-reposition shifter (relative
/// positioning, margin collapse). Moves `LayoutBox`, a persisted `InlineFlow`, the lines that
/// wait in a `ColumnFlowSlice`, **and** every standalone fragment-tree box fragment in the subtree (P2) — all
/// hold absolute coords that an ancestor shift must carry.
///
/// `is_probe`: see `shift_descendants_inner`.
pub fn shift_descendants(dom: &mut EcsDom, children: &[Entity], delta: Vector, is_probe: bool) {
    shift_descendants_inner(dom, children, delta, false, is_probe);
}

/// Iterative tree walk that shifts the layout output of a subtree by `delta`.
///
/// When `block_only` is true, shift block-level entities and static non-atomic inline
/// boxes whose line rectangles follow their containing block. Walk through other children.
///
/// `is_probe`: the shift belongs to a measurement. A probe writes boxes and the line
/// rectangles of inline elements, so these two move. It writes no `InlineFlow`, no
/// `ColumnFlowSlice` and no box fragment: what is there comes from a definitive layout and
/// stays where that layout put it.
fn shift_descendants_inner(
    dom: &mut EcsDom,
    children: &[Entity],
    delta: Vector,
    block_only: bool,
    is_probe: bool,
) {
    let placement = elidex_ecs::Placement::from_probe(is_probe);
    let mut stack: Vec<_> = children.iter().map(|&child| (child, delta)).collect();
    while let Some((child, inherited)) = stack.pop() {
        let delta = crate::positioned::descendant_shift(dom, child, inherited);
        if delta == Vector::<f32>::ZERO {
            continue;
        }
        let skip_shift = block_only
            && !dom
                .world()
                .get::<&elidex_plugin::ComputedStyle>(child)
                .is_ok_and(|style| {
                    is_block_level(style.display)
                        || (crate::inline::is_static_inline(&style)
                            && dom
                                .output::<elidex_ecs::NonAtomicInlineBox>(child)
                                .is_some())
                });
        if !skip_shift {
            if let Some(mut lb) = dom.output_mut::<LayoutBox>(child, placement) {
                lb.content.origin += delta;
            }
            // The boxes of an inline element on its lines go with the box around them.
            if let Some(mut rects) = dom.output_mut::<InlineClientRects>(child, placement) {
                for rect in &mut rects.0 {
                    rect.origin += delta;
                }
            }
        }
        // A probe writes none of the output below.
        if !is_probe {
            // A persisted `InlineFlow` stores ABSOLUTE physical coordinates that render
            // consumes directly, so a subtree shift (relative positioning, out-of-flow
            // placement, atomic-inline reposition, margin collapse) must move it too —
            // else the converged inline text repaints at its pre-shift position. This is
            // NOT gated by the `block_only` `LayoutBox` filter: the run-start entity
            // carrying the flow is typically a styleless text node (which `block_only`
            // skips), yet its glyphs still move with the shifted ancestor block.
            // `InlineFlow` holds physical-per-axis values (the is_vertical fold at
            // persist): `block_start` = physical y (horizontal) / x (vertical),
            // `inline_start` = physical x (horizontal) / y (vertical) — so the physical
            // `delta` projects onto each field by the IFC's writing mode (the run-start
            // entity can be separated from the IFC by boxless ancestors).
            if dom.output::<InlineFlow>(child).is_some() {
                let is_vertical = crate::helpers::box_parent_of_reached_child(dom, child)
                    .and_then(|p| crate::try_get_style(dom, p))
                    .is_some_and(|s| !s.writing_mode.is_horizontal());
                if let Some(mut flow) = dom.output_mut::<InlineFlow>(child, placement) {
                    for frag in &mut flow.fragments {
                        shift_lines(&mut frag.lines, delta, is_vertical);
                    }
                }
            }
            // The lines of a run that breaks between columns wait on their block container until
            // the column ends (`ColumnFlowSlice`), and go with it.
            if dom.output::<ColumnFlowSlice>(child).is_some() {
                let is_vertical = crate::try_get_style(dom, child)
                    .is_some_and(|style| !style.writing_mode.is_horizontal());
                if let Some(mut slice) = dom.output_mut::<ColumnFlowSlice>(child, placement) {
                    for (_, lines) in &mut slice.flow_groups {
                        shift_lines(lines, delta, is_vertical);
                    }
                }
            }
            // The box fragments that a multicol container in this subtree wrote hold absolute
            // coords too. Un-gated by `block_only`; O(1) via the entity index, and a no-op for
            // an entity without fragments.
            dom.fragment_tree_mut().shift_entity(child, delta);
        }
        // Always walk descendants regardless of block_only filter.
        let descendants = dom.composed_children(child);
        stack.extend(descendants.into_iter().map(|node| (node, delta)));
    }
}

/// Move lines by a physical `delta`. `is_vertical` is of the block container that they are in.
fn shift_lines(lines: &mut [InlineFlowLine], delta: Vector, is_vertical: bool) {
    let (d_block, d_inline) = if is_vertical {
        (delta.x, delta.y)
    } else {
        (delta.y, delta.x)
    };
    for line in lines {
        line.block_start += d_block;
        for run in &mut line.runs {
            *run.inline_start_mut() += d_inline;
        }
    }
}
