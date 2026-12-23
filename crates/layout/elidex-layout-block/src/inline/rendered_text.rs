//! Inline inputs to HTML §3.2.7 rendered text collection, before line packing.

use elidex_ecs::{EcsDom, Entity, PseudoElementMarker};
use elidex_plugin::{ComputedStyle, Visibility};

use super::{collapses_away, collect_inline_items, InlineItem};

/// A contribution in content order, identified by its source node.
#[derive(Debug, PartialEq, Eq)]
pub enum RenderedInline {
    /// Step 4, after white-space processing and text transformation.
    Text(Entity, String),
    /// Step 5, an HTML br distinct from a line feed in preserved text.
    Break(Entity),
    /// A separate box to visit in place, including out-of-flow children.
    /// Its own visibility does not decide the visibility of its descendants.
    Box(Entity),
}

/// Collect a complete inline formatting context (IFC), then select its
/// contributions by source node. Supply the same parent and child run as
/// inline layout. The caller selects the nodes in the requested subtree.
///
/// HTML §3.2.7 rendered text collection steps 1–5. Starting a new IFC
/// at an inline read root would incorrectly strip a space between that
/// root and its siblings. Selecting by node after transformation also
/// keeps an expansion such as uppercase ß together.
#[must_use]
pub fn rendered_inline_items(
    dom: &EcsDom,
    parent: Entity,
    children: &[Entity],
    includes: impl Fn(Entity) -> bool,
) -> Vec<RenderedInline> {
    let style = crate::get_style(dom, parent);
    let (mut items, ..) = collect_inline_items(dom, children, &style, parent, None, false);
    trim_block_end(&mut items);
    items
        .into_iter()
        .filter_map(|item| {
            let (source, _) = item.source();
            if !includes(source) || dom.world().get::<&PseudoElementMarker>(source).is_ok() {
                return None;
            }
            match item {
                InlineItem::Atomic { .. } | InlineItem::Placeholder(_) => {
                    Some(RenderedInline::Box(source))
                }
                InlineItem::Text(run) => {
                    // Step 2 uses the style owner, which for Text is its parent.
                    if run.text.is_empty()
                        || dom
                            .world()
                            .get::<&ComputedStyle>(run.entity)
                            .is_ok_and(|s| s.visibility != Visibility::Visible)
                    {
                        return None;
                    }
                    // The collector uses the br itself for both the source and
                    // style owner. Generated content and empty edges were excluded.
                    if source == run.entity {
                        Some(RenderedInline::Break(source))
                    } else {
                        Some(RenderedInline::Text(source, run.text))
                    }
                }
            }
        })
        .collect()
}

/// Step 4 retains the collapsed space at a soft wrap. The shared collector
/// already handles br as a preserved break. Only the block end remains.
fn trim_block_end(items: &mut [InlineItem]) {
    for item in items.iter_mut().rev() {
        match item {
            InlineItem::Placeholder(_) => {}
            InlineItem::Atomic { .. } => break,
            InlineItem::Text(run) if run.text.is_empty() => {}
            InlineItem::Text(run) => {
                if run.text.ends_with(' ') && collapses_away(" ", run.white_space) {
                    run.text.pop();
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests;
