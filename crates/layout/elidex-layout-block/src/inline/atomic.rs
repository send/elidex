//! Layout of atomic inline items (inline-block, inline-flex, etc.).

use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{CssSize, Point};

use super::InlineItem;

#[cfg(test)]
thread_local! {
    pub(super) static ATOMIC_LAYOUTS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}

/// Layout all atomic inline items (`inline-block`, etc.) and fill their dimensions.
///
/// Returns a per-atomic map `entity → un-offset margin-box origin`: the origin the
/// box has BEFORE any relative offset, taken from the un-offset `LayoutBox`
/// `dispatch.layout` returns (`dispatch_layout_child` bakes `apply_relative_offset`
/// into the *ECS* box for `position:relative` but returns the un-offset box). The
/// persist block uses this as the reposition delta basis (`reposition_atomic_box`):
/// `delta = on-line target − un-offset origin` repositions a relpos atomic to its
/// on-line position while preserving its applied offset, and is byte-identical to
/// reading the ECS box origin for a static/sticky atomic (no offset baked) — so the
/// static path is unchanged (slice 3p-a) and the positioned path converges
/// (slice 3p-b-2). The basis is the un-offset origin (not `content_origin`) so a
/// vertical-rl asymmetric box does not shift (its un-offset `margin_box().origin`
/// differs from `content_origin`).
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_atomic_items(
    dom: &mut EcsDom,
    items: &mut [InlineItem],
    containing_inline_size: f32,
    containing_block_size: Option<f32>,
    known_block_size: Option<f32>,
    content_origin: Point,
    env: &crate::LayoutEnv<'_>,
    flow: elidex_plugin::WritingModeContext,
) -> HashMap<Entity, Point> {
    let is_vertical = !flow.is_horizontal();
    let mut unoffset_origins = HashMap::new();
    let (containing, containing_width_definite) = if is_vertical {
        (
            CssSize::definite(
                containing_block_size
                    .or(known_block_size)
                    .unwrap_or(containing_inline_size),
                containing_inline_size,
            ),
            containing_block_size.is_some(),
        )
    } else {
        (
            CssSize {
                width: containing_inline_size,
                height: containing_block_size,
            },
            true,
        )
    };
    for item in items.iter_mut() {
        if let InlineItem::Atomic {
            entity,
            inline_size,
            block_size,
            ..
        } = item
        {
            let mut input = crate::LayoutInput {
                available_height_if_indefinite: known_block_size
                    .filter(|_| !is_vertical)
                    .map(|size| (size, crate::SizeOrigin::Set)),
                basis: crate::PercentageBasis::new(
                    containing_width_definite.then_some(containing.width),
                    containing.height,
                    flow,
                ),
                item_context: crate::ItemContext::NormalFlow,
                assigned: crate::UsedAssignment::default(),
                containing,
                offset: content_origin,
                font_db: env.font_db,
                depth: env.depth + 1,
                float_ctx: None,
                scroll_limits: env.scroll_limits,
                viewport: None,
                fragmentainer: None,
                break_token: None,
                subgrid: None,
                layout_generation: env.layout_generation,
                is_probe: env.is_probe,
            };
            if env.measures_cell {
                let style = crate::get_style(dom, *entity);
                crate::block::size_child_of_measured_cell(dom, *entity, &style, &mut input);
            }
            #[cfg(test)]
            ATOMIC_LAYOUTS.with(|n| n.set(n.get() + 1));
            let lb = env.dispatch.layout(dom, *entity, &input).layout_box;
            let margin_box = lb.margin_box();
            // The returned box is un-offset (dispatch returns the original box;
            // the relative offset is inserted into ECS separately). Record its
            // origin as the reposition delta basis (see doc above).
            unoffset_origins.insert(*entity, margin_box.origin);
            if is_vertical {
                *inline_size = margin_box.size.height;
                *block_size = margin_box.size.width;
            } else {
                *inline_size = margin_box.size.width;
                *block_size = margin_box.size.height;
            }
        }
    }
    unoffset_origins
}
