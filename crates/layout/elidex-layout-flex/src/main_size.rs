//! The main size of the container (CSS Flexbox 1 §9.2 step 3) and the max-content
//! contributions of the items that it is made of (§9.9.1.1, §9.9.3).

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::AxisSizing, clamp_min_max, ItemContext, LayoutInput, UsedAssignment,
};
use elidex_plugin::ComputedStyle;

use super::{algo::LayoutEnv, FlexContext, FlexItem};

/// How the container gets its inner size on one axis.
#[derive(Clone, Copy)]
pub(crate) enum ContainerSizing {
    /// The size does not depend on the items.
    Known(f32),
    /// The size of the content, within the container's own minimum and maximum.
    Content { min: f32, max: f32 },
}

impl ContainerSizing {
    /// The used inner size. Alignment on the axis uses it, and flexing on the main axis.
    pub(crate) fn used(self, content: impl FnOnce() -> f32) -> f32 {
        match self {
            Self::Known(size) => size,
            Self::Content { min, max } => clamp_min_max(content(), min, max),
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

/// What one layout at the width of the container tells about the height of an item.
#[derive(Clone, Copy)]
pub(crate) struct Measured {
    /// The size for a flex basis of `auto` or `content`.
    pub(crate) base: f32,
    /// The size of the content, without a stated height. `None`: the formatter does not
    /// report it and the height is stated (`#11-layout-outcome-without-content-size`).
    pub(crate) content: Option<f32>,
}

/// The measurement of `child`, made at the first call.
pub(crate) fn measured(
    cell: &mut Option<Measured>,
    dom: &mut EcsDom,
    child: Entity,
    style: &ComputedStyle,
    ctx: &FlexContext,
    env: &LayoutEnv<'_>,
) -> Measured {
    *cell.get_or_insert_with(|| {
        // §4.5: a percentage height does not set the size of the content.
        let mut basis = ctx.item_basis();
        if style.height.depends_on_percentage() {
            basis.size.height = None;
        }
        let input = LayoutInput {
            item_context: ItemContext::Independent,
            // The base size and the size of the content ignore the item's limits (§9.2 step 3,
            // §4.5); `collect_flex_items` and `main_contribution` apply them.
            assigned: UsedAssignment {
                limits_by_parent: elidex_plugin::Size {
                    width: false,
                    height: true,
                },
                ..Default::default()
            },
            ..LayoutInput::probe(env, basis, ctx.content_width)
        };
        let outcome = env.dispatch.layout(dom, child, &input);
        let height = outcome.layout_box.content.size.height;
        let stated = AxisSizing::new(style, false)
            .specified(basis.size.height, 0.0)
            .is_some();
        // It is a block size, so not for an item in a vertical writing mode.
        let reported = outcome
            .natural_block_size
            .filter(|_| style.writing_mode.is_horizontal());
        let content = reported.or((!stated).then_some(height));
        Measured {
            base: height,
            content,
        }
    })
}

/// The max-content contribution of `item` to a vertical main axis (§9.9.3), without its
/// edges.
pub(crate) fn main_contribution(
    dom: &mut EcsDom,
    item: &FlexItem,
    style: &ComputedStyle,
    cell: &mut Option<Measured>,
    ctx: &FlexContext,
    env: &LayoutEnv<'_>,
) -> f32 {
    let grows = item.grow > 0.0;
    let shrinks = item.shrink > 0.0;
    let preferred = AxisSizing::new(style, false).specified(ctx.main_reference, item.pb_main);
    // The base size is the preferred size, so the contribution is not less than it.
    let base_is_preferred = preferred.is_some() && style.flex_basis.is_auto();
    if !grows && (!shrinks || base_is_preferred) {
        return item.hypo_main;
    }
    // Without a content size the flex base size stands in for it.
    let content = measured(cell, dom, item.entity, style, ctx, env)
        .content
        .unwrap_or(item.flex_base_size);
    let mut size = content.max(preferred.unwrap_or(0.0));
    if !grows {
        size = size.min(item.flex_base_size);
    }
    if !shrinks {
        size = size.max(item.flex_base_size);
    }
    clamp_min_max(size, item.min_main, item.max_main)
}
