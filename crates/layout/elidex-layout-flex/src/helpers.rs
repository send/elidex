//! Box model helpers, item collection, and automatic minimum size computation.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::AxisSizing, clamp_min_max, effective_align, horizontal_pb, intrinsic, sanitize,
    sanitize_border, vertical_pb, LayoutInput,
};
use elidex_plugin::{ComputedStyle, Visibility};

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
pub(crate) fn collect_flex_items<'a>(
    dom: &mut EcsDom,
    parent: Entity,
    container_style: &'a ComputedStyle,
    children: &[Entity],
    ctx: &FlexContext,
    env: &super::algo::LayoutEnv<'_>,
) -> Vec<FlexItem<'a>> {
    let mut items = Vec::new();
    let mut remaining = children;
    while let Some((child, child_style, text)) =
        elidex_layout_block::items::next_in_flow(dom, parent, container_style, &mut remaining, env)
    {
        let source_order = items.len();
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
        let flex_base_size = if let Some(run) = &text {
            if child_style.writing_mode.is_horizontal() == ctx.horizontal {
                run.sizes.max_content
            } else {
                let mut probe = LayoutInput::probe(env, ctx.item_basis(), ctx.content_width);
                // Flexbox §9.2 step 3: a vertical text run wraps at the
                // same available cross size as in final placement.
                probe.containing.height = ctx.resolved_height;
                probe.available_height_if_indefinite = ctx
                    .known_height
                    .map(|h| (h, elidex_layout_block::SizeOrigin::Set));
                let height = elidex_layout_block::items::layout_item(
                    dom,
                    child,
                    Some(run),
                    &probe,
                    env.dispatch,
                )
                .natural_block_size
                .unwrap_or_default();
                measured = Some(main_size::Measured {
                    base: height,
                    content: Some(height),
                });
                height
            }
        } else if let Some(px) = basis {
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
        let minimum = if ctx.horizontal {
            &child_style.min_width
        } else {
            &child_style.min_height
        };
        let main_is_own_inline = child_style.writing_mode.is_horizontal() == ctx.horizontal;
        if !minimum.is_auto()
            || child_style.overflow_x.allows_programmatic_scroll()
            || child_style.overflow_y.allows_programmatic_scroll()
        {
            // CSS Overflow 3 §3.1. Even a single-axis scroll container
            // keeps the zero automatic minimum from `limits`.
        } else {
            // The size of the content, or the preferred or the maximum size if that is smaller.
            let content = if let Some(run) = &text {
                if main_is_own_inline {
                    run.sizes.min_content
                } else {
                    flex_base_size
                }
            } else if main_is_own_inline {
                let reference = ctx.item_basis().size;
                intrinsic::content_sizes(dom, child, reference, &env.deeper()).min_content
            } else if ctx.horizontal {
                block_axis_minimum(dom, child, &child_style, ctx, env)
            } else {
                // Until grid and table report their content size, a stated height
                // is no evidence for a content floor (#11-layout-outcome-without-content-size).
                main_size::measured(&mut measured, dom, child, &child_style, ctx, env)
                    .content
                    .unwrap_or(0.0)
            };
            let preferred = main.specified(ctx.main_reference, pb_main);
            // With the limit of the base size: the same content or preferred size gives both.
            min_main = limit_base_size(content)
                .min(preferred.unwrap_or(f32::INFINITY))
                .min(max_main);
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
            text,
            entity: child,
            source_order,
            order: child_style.order,
            flex_base_size,
            basis_is_definite: basis.is_some(),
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
            writing_mode: child_style.writing_mode,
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
            asked_main: None,
            margin_cross_start,
        };
        if item.text.is_some() {
            item.main_contribution = item.hypo_main;
        } else if ctx.needs_content_height {
            item.main_contribution =
                main_size::main_contribution(dom, &item, &child_style, &mut measured, ctx, env);
        }
        items.push(item);
    }
    items
}

/// Content size suggestion for a vertical item in a row (CSS Flexbox 1 §4.5).
/// Use the natural block size before applying the preferred width. The probe
/// still has only 1px available (#11-flex-automatic-minimum-measured-at-1px).
fn block_axis_minimum(
    dom: &mut EcsDom,
    child: Entity,
    child_style: &ComputedStyle,
    ctx: &FlexContext,
    env: &super::algo::LayoutEnv<'_>,
) -> f32 {
    // A percentage width does not set the size of the content.
    let mut basis = ctx.item_basis();
    if child_style.width.depends_on_percentage() {
        basis.size.width = None;
    }
    let probe_input = LayoutInput {
        item_context: elidex_layout_block::ItemContext::Independent,
        ..LayoutInput::probe(env, basis, 1.0)
    };
    let probe = env.dispatch.layout(dom, child, &probe_input);
    let stated = AxisSizing::new(child_style, true)
        .specified(basis.size.width, 0.0)
        .is_some();
    probe.natural_block_size.unwrap_or(if stated {
        0.0
    } else {
        probe.layout_box.content.size.width
    })
}
