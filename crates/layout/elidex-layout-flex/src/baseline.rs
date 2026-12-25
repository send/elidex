//! Baseline alignment helpers for flex layout (CSS Flexbox §9.4).

use elidex_ecs::EcsDom;

use super::FlexItem;

/// Read each item's baseline from the ECS `LayoutBox` after cross-size layout, which lays out
/// every item that is aligned by its baseline.
///
/// The baseline is stored as an offset from the item's margin-box cross-start edge,
/// so it can be compared directly across items in the same line.
pub(crate) fn read_item_baselines(dom: &EcsDom, items: &mut [FlexItem], horizontal: bool) {
    for item in items
        .iter_mut()
        .filter(|item| item.aligns_by_baseline(horizontal))
    {
        if let Some(child_lb) = dom.output::<elidex_plugin::LayoutBox>(item.entity) {
            let cross_start_pb = child_lb.padding.top + child_lb.border.top;
            item.first_baseline = child_lb
                .first_baseline
                .map(|bl| item.margin_cross_start + cross_start_pb + bl);
        }
    }
}
