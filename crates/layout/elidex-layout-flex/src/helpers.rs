//! Box model helpers, item collection, and automatic minimum size computation.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::AxisSizing, clamp_min_max, effective_align, horizontal_pb, sanitize, sanitize_border,
    vertical_pb, LayoutInput,
};
use elidex_plugin::{BoxSizing, ComputedStyle, Dimension, Display, FlexBasis, Visibility};

use super::{resolve_flex_basis, FlexContext, FlexItem};

/// Compute padding+border on main and cross axes.
pub(crate) fn compute_pb(
    style: &ComputedStyle,
    horizontal: bool,
    containing_width: f32,
) -> (f32, f32) {
    let p = elidex_layout_block::resolve_padding(style, containing_width);
    let b = sanitize_border(style);
    let h = horizontal_pb(&p, &b);
    let v = vertical_pb(&p, &b);
    if horizontal {
        (h, v)
    } else {
        (v, h)
    }
}

/// Collect flex items from children, resolving styles and computing metrics.
#[allow(clippy::too_many_lines)]
pub(crate) fn collect_flex_items(
    dom: &mut EcsDom,
    children: &[Entity],
    ctx: &FlexContext,
    env: &super::algo::LayoutEnv<'_>,
) -> Vec<FlexItem> {
    let mut items = Vec::new();
    for (source_order, &child) in children.iter().enumerate() {
        let Some(child_style) = elidex_layout_block::try_get_style(dom, child) else {
            continue;
        };
        if child_style.display == Display::None {
            continue;
        }
        // Absolutely positioned flex children are removed from flex layout.
        if elidex_layout_block::positioned::is_absolutely_positioned(&child_style) {
            continue;
        }

        let item_inline = ctx.item_basis().inline().unwrap_or(0.);
        let (pb_main, pb_cross) = compute_pb(&child_style, ctx.horizontal, item_inline);

        // Flex §8.1: detect auto margins before resolving to 0.
        let (
            margin_main_start_auto,
            margin_main_end_auto,
            margin_cross_start_auto,
            margin_cross_end_auto,
        ) = if ctx.horizontal {
            let (ms, me) = if ctx.reversed_main() {
                (
                    child_style.margin_right == Dimension::Auto,
                    child_style.margin_left == Dimension::Auto,
                )
            } else {
                (
                    child_style.margin_left == Dimension::Auto,
                    child_style.margin_right == Dimension::Auto,
                )
            };
            (
                ms,
                me,
                child_style.margin_top == Dimension::Auto,
                child_style.margin_bottom == Dimension::Auto,
            )
        } else {
            let (ms, me) = if ctx.reversed_main() {
                (
                    child_style.margin_bottom == Dimension::Auto,
                    child_style.margin_top == Dimension::Auto,
                )
            } else {
                (
                    child_style.margin_top == Dimension::Auto,
                    child_style.margin_bottom == Dimension::Auto,
                )
            };
            (
                ms,
                me,
                child_style.margin_left == Dimension::Auto,
                child_style.margin_right == Dimension::Auto,
            )
        };

        let margin = elidex_layout_block::resolve_margins(&child_style, item_inline);
        let horizontal_margin = margin.left + margin.right;
        let vertical_margin = margin.top + margin.bottom;
        let (margin_main, margin_cross, margin_cross_start) = if ctx.horizontal {
            (horizontal_margin, vertical_margin, margin.top)
        } else {
            (vertical_margin, horizontal_margin, margin.left)
        };

        // Flex §4.4: visibility:collapse detection.
        let collapsed = child_style.visibility == Visibility::Collapse;

        // CSS spec: stretch only applies when the cross-size property is auto.
        let cross_size_auto = if ctx.horizontal {
            matches!(child_style.height, Dimension::Auto)
        } else {
            matches!(child_style.width, Dimension::Auto)
        };

        let basis = resolve_flex_basis(&child_style, ctx.horizontal, ctx.main_reference, pb_main);
        // CSS Flexbox §9.2 step 3(B): flex-basis: content → max-content size.
        // flex-basis: auto with width: auto → layout at container width.
        let is_content_basis = matches!(child_style.flex_basis, FlexBasis::Content);
        let hypo_main = if let Some(px) = basis {
            sanitize(px).max(0.0)
        } else {
            // content: probe at very large width for max-content.
            // auto (width: auto): probe at container width.
            let probe_width = if is_content_basis {
                1e6
            } else {
                ctx.content_width
            };
            let child_input = LayoutInput {
                item_context: elidex_layout_block::ItemContext::Independent,
                viewport: env.viewport,
                basis: ctx.item_basis(),
                ..LayoutInput::probe(env, probe_width)
            };
            let child_lb = (env.layout_child)(dom, child, &child_input).layout_box;
            if ctx.horizontal {
                child_lb.content.size.width
            } else {
                child_lb.content.size.height
            }
        };

        let (mut min_main, max_main) =
            AxisSizing::new(&child_style, ctx.horizontal).limits(ctx.main_reference, pb_main);
        // CSS Flexbox §4.5: resolve the automatic minimum separately.
        let minimum = if ctx.horizontal {
            child_style.min_width
        } else {
            child_style.min_height
        };
        if minimum == Dimension::Auto {
            min_main = compute_automatic_minimum(dom, child, &child_style, ctx, env, pb_main);
            // #11-flex-automatic-minimum-uses-specified-size: retain the existing border-box adjustment until the probe ignores the preferred main size.
            if child_style.box_sizing == BoxSizing::BorderBox {
                min_main = (min_main - pb_main).max(0.);
            }
        }
        // Flex base size is pre-clamp (CSS Flexbox §9.2 step 3).
        let flex_base_size = hypo_main;
        // Clamp hypothetical main size by min/max (CSS §9.5 step 5).
        let hypo_main = clamp_min_max(hypo_main, min_main, max_main);

        let cross = AxisSizing::new(&child_style, !ctx.horizontal);
        let reference = if ctx.horizontal {
            ctx.resolved_height
        } else {
            ctx.resolved_width
        };
        let (min_cross, max_cross) = cross.limits(reference, pb_cross);
        let preferred_cross = cross
            .specified(reference, pb_cross)
            .map(|size| clamp_min_max(size, min_cross, max_cross));
        items.push(FlexItem {
            min_cross,
            max_cross,
            entity: child,
            source_order,
            order: child_style.order,
            flex_base_size,
            hypo_main,
            grow: child_style.flex_grow,
            shrink: child_style.flex_shrink,
            margin,
            margin_main,
            margin_cross,
            pb_main,
            pb_cross,
            final_main: hypo_main,
            final_cross: 0.0,
            align: effective_align(child_style.align_self, ctx.align_items),
            cross_size_auto,
            preferred_cross,
            min_main,
            max_main,
            margin_main_start_auto,
            margin_main_end_auto,
            margin_cross_start_auto,
            margin_cross_end_auto,
            collapsed,
            first_baseline: None,
            margin_cross_start,
        });
    }
    items
}

/// Compute Flex §4.5 automatic minimum size for a flex item with `min-width: auto`.
///
/// `automatic_minimum` = min(`content_based_minimum`, `specified_size_suggestion`)
/// `content_based_minimum` = min-content size (content probe at 1px)
/// `specified_size_suggestion` = flex-basis or width/height if definite, else infinity
/// overflow != visible → return 0 (clamped minimum)
fn compute_automatic_minimum(
    dom: &mut EcsDom,
    child: Entity,
    child_style: &ComputedStyle,
    ctx: &FlexContext,
    env: &super::algo::LayoutEnv<'_>,
    pb_main: f32,
) -> f32 {
    use elidex_plugin::Overflow;

    // Flex §4.5: overflow != visible → clamped minimum (0).
    let overflow = if ctx.horizontal {
        child_style.overflow_x
    } else {
        child_style.overflow_y
    };
    if overflow != Overflow::Visible {
        return 0.0;
    }

    // CSS Flexbox §4.5: a preferred percentage main size must not set
    // the content size suggestion. Preserve the cross-axis reference.
    let preferred = if ctx.horizontal {
        child_style.width
    } else {
        child_style.height
    };
    let mut basis = ctx.item_basis();
    if matches!(preferred, Dimension::Percentage(_)) {
        if ctx.horizontal {
            basis.size.width = None;
        } else {
            basis.size.height = None;
        }
    }
    let probe_input = LayoutInput {
        item_context: elidex_layout_block::ItemContext::Independent,
        viewport: env.viewport,
        basis,
        ..LayoutInput::probe(env, 1.0)
    };
    let probe_lb = (env.layout_child)(dom, child, &probe_input).layout_box;
    let content_min = if ctx.horizontal {
        probe_lb.content.size.width
    } else {
        probe_lb.content.size.height
    };

    // Specified size suggestion (CSS Flexbox §4.5):
    // Comes from the item's computed main size property (width/height),
    // NOT from flex-basis.
    let specified_suggestion = {
        match preferred {
            Dimension::Length(px) if px.is_finite() => {
                if child_style.box_sizing == BoxSizing::BorderBox {
                    (px - pb_main).max(0.0)
                } else {
                    px
                }
            }
            _ => f32::INFINITY,
        }
    };

    content_min.min(specified_suggestion)
}
