//! Baseline alignment helpers for flex layout (CSS Flexbox §9.4).

use elidex_ecs::EcsDom;

use super::FlexContext;
use super::FlexItem;

/// Read each item's baseline from the ECS `LayoutBox` after cross-size layout.
///
/// The baseline is stored as an offset from the item's margin-box cross-start edge,
/// so it can be compared directly across items in the same line.
pub(crate) fn read_item_baselines(dom: &mut EcsDom, items: &mut [FlexItem], ctx: &FlexContext) {
    for item in items.iter_mut() {
        if !item.participates_in_baseline() {
            continue;
        }
        if let Ok(child_lb) = dom.world().get::<&elidex_plugin::LayoutBox>(item.entity) {
            let cross_start_pb = if ctx.horizontal {
                child_lb.padding.top + child_lb.border.top
            } else {
                child_lb.padding.left + child_lb.border.left
            };
            item.first_baseline = child_lb
                .first_baseline
                .map(|bl| item.margin_cross_start + cross_start_pb + bl);
        }
    }
}
