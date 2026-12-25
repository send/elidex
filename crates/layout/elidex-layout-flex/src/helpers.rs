//! Box model helpers, item collection, and automatic minimum size computation.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::AxisSizing, clamp_min_max, effective_align, horizontal_pb, sanitize, sanitize_border,
    vertical_pb, LayoutInput,
};
use elidex_plugin::{BoxSizing, ComputedStyle, Overflow, Visibility};

use super::{main_size, resolve_flex_basis, FlexContext, FlexItem};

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

/// 2^26 px. A line of 2^20 such items is 2^46 px long, where a step of `f64` is 1/64 px.
const MAX_BASE_SIZE: f32 = 67_108_864.0;

/// Limit a flex base size, or a size that is compared with it, to a range where the sums of
/// §9.7 keep a difference of less than a pixel (CSS Values 4 §5.1 allows a finite range).
pub(crate) fn limit_base_size(size: f32) -> f32 {
    size.min(MAX_BASE_SIZE)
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
        let child_style = elidex_layout_block::try_get_style(dom, child);
        // Absolutely positioned flex children are removed from flex layout.
        let Some(child_style) = child_style
            .filter(|style| elidex_layout_block::helpers::is_container_item(Some(style)))
        else {
            continue;
        };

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
                    child_style.margin_right.is_auto(),
                    child_style.margin_left.is_auto(),
                )
            } else {
                (
                    child_style.margin_left.is_auto(),
                    child_style.margin_right.is_auto(),
                )
            };
            (
                ms,
                me,
                child_style.margin_top.is_auto(),
                child_style.margin_bottom.is_auto(),
            )
        } else {
            let (ms, me) = if ctx.reversed_main() {
                (
                    child_style.margin_bottom.is_auto(),
                    child_style.margin_top.is_auto(),
                )
            } else {
                (
                    child_style.margin_top.is_auto(),
                    child_style.margin_bottom.is_auto(),
                )
            };
            (
                ms,
                me,
                child_style.margin_left.is_auto(),
                child_style.margin_right.is_auto(),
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
            child_style.height.is_auto()
        } else {
            child_style.width.is_auto()
        };

        let basis = resolve_flex_basis(&child_style, ctx.horizontal, ctx.main_reference, pb_main);
        // CSS Flexbox §9.2 step 3(B): flex-basis: content → max-content size.
        // flex-basis: auto with width: auto → layout at container width.
        let is_content_basis = child_style.flex_basis.is_content();
        // A vertical main axis: at most one measurement for the base size, the automatic
        // minimum and the contribution, made when the first of them needs it.
        let mut measured = None;
        // Flex base size is pre-clamp (CSS Flexbox §9.2 step 3).
        let flex_base_size = if let Some(px) = basis {
            sanitize(px)
        } else if !ctx.horizontal {
            main_size::measured(&mut measured, dom, child, &child_style, ctx, env).base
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
                // The base size ignores the item's limits (CSS Flexbox 1 §9.2 step 3); they
                // are applied to the hypothetical size below.
                assigned: elidex_layout_block::UsedAssignment {
                    limits_by_parent: elidex_plugin::Size {
                        width: true,
                        height: false,
                    },
                    ..Default::default()
                },
                viewport: env.viewport,
                ..LayoutInput::probe(env, ctx.item_basis(), probe_width)
            };
            let child_lb = env.dispatch.layout(dom, child, &child_input).layout_box;
            child_lb.content.size.width
        };
        let flex_base_size = limit_base_size(flex_base_size);

        let main = AxisSizing::new(&child_style, ctx.horizontal);
        let (mut min_main, max_main) = main.limits(ctx.main_reference, pb_main);
        // CSS Flexbox §4.5: resolve the automatic minimum separately.
        let (minimum, overflow) = if ctx.horizontal {
            (&child_style.min_width, child_style.overflow_x)
        } else {
            (&child_style.min_height, child_style.overflow_y)
        };
        if !minimum.is_auto() || overflow != Overflow::Visible {
            // `limits` gives 0 for `auto`.
        } else if !ctx.horizontal && child_style.writing_mode.is_horizontal() {
            // The main axis is the item's block axis: the size of the content, or the
            // preferred or the maximum size if that is smaller.
            let content = main_size::measured(&mut measured, dom, child, &child_style, ctx, env)
                .content
                .unwrap_or(f32::INFINITY);
            let preferred = main.specified(ctx.main_reference, pb_main);
            // With the limit of the base size: the same content or preferred size gives both.
            min_main = limit_base_size(content)
                .min(preferred.unwrap_or(f32::INFINITY))
                .min(max_main);
        } else {
            // On a vertical main axis only an item in a vertical writing mode comes here. That
            // axis is its inline axis, so the minimum is a min-content size, which a layout at
            // the real width does not give (`#11-flex-automatic-minimum-measured-at-1px`).
            min_main = limit_base_size(compute_automatic_minimum(
                dom,
                child,
                &child_style,
                ctx,
                env,
                pb_main,
            ));
            // #11-flex-automatic-minimum-uses-specified-size: retain the existing border-box adjustment until the probe ignores the preferred main size.
            if child_style.box_sizing == BoxSizing::BorderBox {
                min_main = (min_main - pb_main).max(0.);
            }
        }
        // The hypothetical main size: clamped, and floored at zero (CSS Flexbox §9.2 step 3).
        let hypo_main = clamp_min_max(flex_base_size, min_main, max_main).max(0.0);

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
        let mut item = FlexItem {
            min_cross,
            max_cross,
            entity: child,
            source_order,
            order: child_style.order,
            flex_base_size,
            hypo_main,
            main_contribution: hypo_main,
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
            align_safety: if child_style.align_self == elidex_plugin::AlignSelf::Auto {
                ctx.align_items_safety
            } else {
                child_style.align_self_safety
            },
            self_start_is_far: super::cross_start_is_far(
                ctx.horizontal,
                child_style.writing_mode,
                child_style.direction,
            ),
            cross_is_own_inline: child_style.writing_mode.is_horizontal() != ctx.horizontal,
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
        };
        if ctx.needs_content_height {
            item.main_contribution =
                main_size::main_contribution(dom, &item, &child_style, &mut measured, ctx, env);
        }
        items.push(item);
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
    // CSS Flexbox §4.5: a preferred percentage main size must not set
    // the content size suggestion. Preserve the cross-axis reference.
    let preferred = if ctx.horizontal {
        &child_style.width
    } else {
        &child_style.height
    };
    let mut basis = ctx.item_basis();
    if preferred.depends_on_percentage() {
        if ctx.horizontal {
            basis.size.width = None;
        } else {
            basis.size.height = None;
        }
    }
    let probe_input = LayoutInput {
        item_context: elidex_layout_block::ItemContext::Independent,
        viewport: env.viewport,
        ..LayoutInput::probe(env, basis, 1.0)
    };
    let probe_lb = env.dispatch.layout(dom, child, &probe_input).layout_box;
    let content_min = if ctx.horizontal {
        probe_lb.content.size.width
    } else {
        probe_lb.content.size.height
    };

    // Specified size suggestion (CSS Flexbox §4.5):
    // Comes from the item's computed main size property (width/height),
    // NOT from flex-basis.
    let specified_suggestion = {
        match preferred.used_value(None) {
            Some(px) if px.is_finite() => {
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
