//! The main size of the container (CSS Flexbox 1 §9.2 step 3) and the max-content
//! contributions of the items that it is made of (§9.9.1.1, §9.9.3).

use elidex_ecs::EcsDom;
use elidex_layout_block::{
    block::AxisSizing, clamp_min_max, ItemContext, LayoutInput, LayoutOutcome,
};
use elidex_plugin::ComputedStyle;

use super::{algo::LayoutEnv, FlexContext, FlexItem};

/// How the container gets its inner main size.
#[derive(Clone, Copy)]
pub(crate) enum MainSizing {
    /// The size does not depend on the items.
    Known(f32),
    /// The max-content size, within the container's own minimum and maximum.
    MaxContent { min: f32, max: f32 },
}

impl MainSizing {
    /// The used inner main size, for flexing (§9.7) and main-axis alignment (§9.5).
    pub(crate) fn used(self, max_content: impl FnOnce() -> f32) -> f32 {
        match self {
            Self::Known(size) => size,
            Self::MaxContent { min, max } => clamp_min_max(max_content(), min, max),
        }
    }
}

/// The max-content main size by the numbered steps of §9.9.1.1 (decision D8 of
/// docs/plans/2026-12-intrinsic-contribution-producer.md: not §9.9.1.2). The inline axis,
/// `compute_flex_intrinsic`, follows with PR 5 of that plan.
/// Collapsed items count here, because they also flex.
pub(crate) fn max_content_size(items: &[FlexItem], gap_main: f32) -> f32 {
    let shrink_factor = |item: &FlexItem| f64::from(item.shrink) * f64::from(item.flex_base_size);
    // 1 and 2. The largest desired flex fraction; all the items are in one line.
    let mut fraction = items
        .iter()
        .map(|item| {
            let grow = f64::from(item.grow);
            let difference = f64::from(item.main_contribution) - f64::from(item.flex_base_size);
            if difference < 0.0 {
                difference / shrink_factor(item)
            } else if grow < 1.0 {
                difference * grow
            } else {
                difference / grow
            }
        })
        .fold(f64::NEG_INFINITY, f64::max);
    // 3. Factors with a sum below 1.
    let grows = fraction > 0.0;
    let factors: f64 = items
        .iter()
        .map(|item| f64::from(if grows { item.grow } else { item.shrink }))
        .sum();
    if factors < 1.0 {
        fraction = if grows {
            fraction / factors
        } else {
            fraction * factors
        };
    }
    // 4 and 5. The sum can be larger than any `f32`.
    let outer: f64 = items
        .iter()
        .map(|item| {
            let factor = if grows {
                f64::from(item.grow)
            } else {
                shrink_factor(item)
            };
            // A zero factor does not flex, also when the fraction is infinite.
            let flexed = if factor > 0.0 { factor * fraction } else { 0.0 };
            (f64::from(item.flex_base_size) + flexed)
                .min(f64::from(item.max_main))
                .max(f64::from(item.min_main))
                + f64::from(item.pb_main)
                + f64::from(item.margin_main)
        })
        .sum();
    with_gaps(outer, items.len(), gap_main)
}

/// The size of a line, in the finite range.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn with_gaps(outer: f64, items: usize, gap_main: f32) -> f32 {
    let gaps = f64::from(gap_main) * items.saturating_sub(1) as f64;
    (outer + gaps).min(f64::from(f32::MAX)) as f32
}

/// The outer final main sizes and the gaps of the longest line.
pub(crate) fn longest_line(items: &[FlexItem], lines: &[(usize, usize)], gap_main: f32) -> f32 {
    lines
        .iter()
        .map(|&(start, end)| {
            let outer: f64 = items[start..end]
                .iter()
                .map(|item| {
                    f64::from(item.final_main)
                        + f64::from(item.pb_main)
                        + f64::from(item.margin_main)
                })
                .sum();
            with_gaps(outer, end - start, gap_main)
        })
        .fold(0.0, f32::max)
}

/// The max-content contribution of `item` to a vertical main axis (§9.9.3), without its
/// edges. `measured` is its content size if the flex base size came from a measurement.
pub(crate) fn main_contribution(
    dom: &mut EcsDom,
    item: &FlexItem,
    style: &ComputedStyle,
    measured: Option<f32>,
    ctx: &FlexContext,
    env: &LayoutEnv<'_>,
) -> f32 {
    let grows = item.grow > 0.0;
    let shrinks = item.shrink > 0.0;
    // The base size is the preferred size, so the contribution is not less than it.
    let base_is_preferred = measured.is_none() && style.flex_basis.is_auto();
    if !grows && (!shrinks || base_is_preferred) {
        return item.hypo_main;
    }
    let preferred = AxisSizing::new(style, false).specified(ctx.main_reference, item.pb_main);
    let content = measured.unwrap_or_else(|| {
        let input = LayoutInput {
            item_context: ItemContext::Independent,
            basis: ctx.item_basis(),
            ..LayoutInput::probe(env, ctx.content_width)
        };
        let outcome = env.dispatch.layout(dom, item.entity, &input);
        let height = outcome.layout_box.content.size.height;
        // Some formatters give no content size, and a stated height is not one: the flex
        // base size stands in for it (`#11-layout-outcome-without-content-size`).
        reported_content(&outcome, style).unwrap_or(if preferred.is_some() {
            item.flex_base_size
        } else {
            height
        })
    });
    let mut size = content.max(preferred.unwrap_or(0.0));
    if !grows {
        size = size.min(item.flex_base_size);
    }
    if !shrinks {
        size = size.max(item.flex_base_size);
    }
    clamp_min_max(size, item.min_main, item.max_main)
}

/// The height of the content of a measured item, apart from its stated height, if its
/// formatter gives it. It is a block size, so not for an item in a vertical writing mode.
pub(crate) fn reported_content(outcome: &LayoutOutcome, style: &ComputedStyle) -> Option<f32> {
    outcome
        .natural_block_size
        .filter(|_| style.writing_mode.is_horizontal())
}
