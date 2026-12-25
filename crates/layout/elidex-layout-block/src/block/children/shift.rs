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
/// `is_probe` — when this reposition happens inside a throwaway measurement pass
/// (see the `shift_descendants_inner` docs), only the `LayoutBox` measurement
/// geometry is moved; the render-consumed persisted state (`InlineFlow` / box store)
/// is left untouched.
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
/// `is_probe` — see the `shift_descendants_inner` docs: during a throwaway probe
/// pass only the `LayoutBox` is shifted, the persisted render state is left put.
pub fn shift_descendants(dom: &mut EcsDom, children: &[Entity], delta: Vector, is_probe: bool) {
    shift_descendants_inner(dom, children, delta, false, is_probe);
}

/// Iterative tree walk that shifts `LayoutBox` (and persisted `InlineFlow`)
/// positions by `delta`.
///
/// When `block_only` is true, only block-level entities (with a `ComputedStyle`)
/// are shifted; non-block children are skipped (but their descendants are still
/// walked).
///
/// `is_probe` (P1 completion, Z-1b-0.5) — the shifter runs inside a **throwaway
/// measurement pass** (intrinsic sizing / 2-pass flex·grid·table re-measure /
/// balanced-multicol probe) whenever an ancestor input has `is_probe == true`. A
/// probe re-lays a subtree, then a **definitive** pass re-lays it again and has the
/// last word before render. So under a probe we move ONLY the `LayoutBox` (the
/// throwaway working geometry the probe measures and the definitive pass overwrites
/// via `insert_one` upsert) and leave the **render-consumed** persisted state put.
/// The two skipped arms are safe for *different* reasons:
///
/// - **`FragmentTree` box store** (dark today, consumed at committed-next): its
///   *write* IS `is_probe`-guarded (multicol `push_box`), so during a probe it
///   holds the *prior definitive pass's* coords. Shifting it here would corrupt
///   that definitive value (the probe never re-pushes it) — this is the load-
///   bearing fix (#316 R4, surfaced via the mid-break box fragment).
/// - **`InlineFlow` component** (visible — render paints it): its *write* is NOT
///   `is_probe`-guarded — the IFC persist (`insert_one`, a replace) re-writes it on
///   every pass, and `clear_inline_flows` + the always-last definitive pass re-lay
///   AND re-shift it (the per-run overwrite-safety the balanced-multicol path
///   documents in `fill_columns_balanced`; the one documented gap is a child the
///   definitive pass leaves un-relaid past the `MAX_OVERFLOW_COLUMNS` runaway cap —
///   a pre-existing stranded-flow truncation, unchanged by this gate). So a probe's
///   shift is *redundant* here today — the probe's transient value is overwritten —
///   and skipping it changes only throwaway intermediate state. The flow of a run that breaks
///   between columns is written by `commit_columns`, which is `is_probe`-guarded, so there
///   it holds a prior-definitive value, as the box store does.
///
/// Net: a probe neither PUSHes nor SHIFTs persisted render state; only the
/// `LayoutBox` measurement geometry moves, and the definitive pass is the last word.
fn shift_descendants_inner(
    dom: &mut EcsDom,
    children: &[Entity],
    delta: Vector,
    block_only: bool,
    is_probe: bool,
) {
    let placement = elidex_ecs::Placement::from_probe(is_probe);
    let mut stack = children.to_vec();
    while let Some(child) = stack.pop() {
        let skip_shift = block_only
            && !crate::try_get_style(dom, child).is_some_and(|s| is_block_level(s.display));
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
        // Under a throwaway probe, only what a probe wrote above moves; the render-
        // consumed persisted state below (`InlineFlow` + box store) is left to the
        // always-last definitive pass. See the fn docstring for why each arm is safe
        // (box store = prior-definitive value to preserve; InlineFlow = re-shifted by
        // the definitive pass anyway). P1 completion, Z-1b-0.5.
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
            // entity carrying the flow is a direct child of the IFC element).
            if dom.output::<InlineFlow>(child).is_some() {
                let is_vertical = dom
                    .get_parent(child)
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
        stack.extend(dom.composed_children(child));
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
