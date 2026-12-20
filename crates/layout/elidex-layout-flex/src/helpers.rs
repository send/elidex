//! Box model helpers, item collection, and automatic minimum size computation.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    adjust_min_max_for_border_box, clamp_min_max, effective_align, horizontal_pb, resolve_min_max,
    sanitize, sanitize_border, vertical_pb, LayoutInput,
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

        let (pb_main, pb_cross) = compute_pb(&child_style, ctx.horizontal, ctx.inline_containing);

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

        let margin = elidex_layout_block::resolve_margins(&child_style, ctx.inline_containing);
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

        let basis = resolve_flex_basis(
            &child_style,
            ctx.direction,
            ctx.container_main,
            ctx.inline_containing,
            ctx.writing_mode,
        );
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
                basis: elidex_layout_block::PercentageBasis::new(
                    Some(ctx.content_width),
                    ctx.resolved_height,
                    ctx.writing_mode,
                ),
                ..LayoutInput::probe(env, probe_width)
            };
            let child_lb = (env.layout_child)(dom, child, &child_input).layout_box;
            if ctx.horizontal {
                child_lb.content.size.width
            } else {
                child_lb.content.size.height
            }
        };

        // Resolve min/max constraints on the main axis.
        // For box-sizing: border-box, subtract padding+border from min/max
        // so they compare correctly with content-level hypo_main.
        let containing_main = ctx.container_main;
        let (raw_min_dim, mut max_main) = if ctx.horizontal {
            (
                child_style.min_width,
                resolve_min_max(child_style.max_width, containing_main, f32::INFINITY),
            )
        } else {
            // Column direction: items' containing block is the flex container itself.
            let ch = ctx.resolved_height;
            (
                child_style.min_height,
                resolve_min_max(child_style.max_height, ch, f32::INFINITY),
            )
        };
        // Flex §4.5: auto min → automatic minimum size (content-based).
        let mut min_main = if raw_min_dim == Dimension::Auto {
            compute_automatic_minimum(dom, child, &child_style, ctx, env, pb_main)
        } else {
            resolve_min_max(raw_min_dim, containing_main, 0.0)
        };
        if child_style.box_sizing == BoxSizing::BorderBox {
            adjust_min_max_for_border_box(&mut min_main, &mut max_main, pb_main);
        }
        // Flex base size is pre-clamp (CSS Flexbox §9.2 step 3).
        let flex_base_size = hypo_main;
        // Clamp hypothetical main size by min/max (CSS §9.5 step 5).
        let hypo_main = clamp_min_max(hypo_main, min_main, max_main);

        let (cross_min, cross_max, cross_basis) = if ctx.horizontal {
            (
                child_style.min_height,
                child_style.max_height,
                ctx.resolved_height,
            )
        } else {
            (
                child_style.min_width,
                child_style.max_width,
                Some(ctx.content_width),
            )
        };
        let mut min_cross = resolve_min_max(cross_min, cross_basis, 0.0);
        let mut max_cross = resolve_min_max(cross_max, cross_basis, f32::INFINITY);
        if child_style.box_sizing == BoxSizing::BorderBox {
            adjust_min_max_for_border_box(&mut min_cross, &mut max_cross, pb_cross);
        }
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
            definite_preferred_cross: false,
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
    let mut basis = elidex_layout_block::PercentageBasis::new(
        Some(ctx.content_width),
        ctx.resolved_height,
        ctx.writing_mode,
    );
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
