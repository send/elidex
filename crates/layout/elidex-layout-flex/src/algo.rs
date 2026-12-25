//! Flexbox algorithm phases: line splitting, cross-size resolution, and positioning.

use elidex_ecs::EcsDom;
use elidex_layout_block::{clamp_min_max, total_gap, LayoutInput};
use elidex_plugin::{AlignItems, CssSize, EdgeSizes, FlexWrap, Point, Size};

use super::align::compute_justify_offsets;
use elidex_layout_block::content_alignment::ContentAlignment;

use super::{rounds::Strut, FlexContext, FlexItem};

/// Re-export shared layout environment from block crate.
pub(crate) use elidex_layout_block::LayoutEnv;

/// Line geometry for positioning items.
pub(crate) struct LineGeometry {
    pub(crate) line_ranges: Vec<(usize, usize)>,
    /// With the extra size of `align-content: stretch`.
    pub(crate) line_cross_sizes: Vec<f32>,
    pub(crate) line_offsets: Vec<f32>,
    /// Per-line maximum baseline for baseline alignment (CSS Flexbox §9.4).
    pub(crate) line_baselines: Vec<f32>,
    pub(crate) container_main: f32,
    pub(crate) container_cross: f32,
}

// ---------------------------------------------------------------------------
// Line splitting (§9.3)
// ---------------------------------------------------------------------------

/// Build the `(start, end)` range of each line, and the line of each strut.
///
/// §9.4 step 4: in the second round a collapsed item has "zero main size" here. elidex reads
/// this as no margins, no padding and no gap either: the later steps ignore the item as if it
/// were `display:none`, so the size that breaks a line is the size the line then has.
/// It is still an item here: after items that are too long it starts a new line.
pub(crate) fn build_line_ranges(
    items: &[FlexItem],
    struts: &[Strut],
    container_main: f32,
    wrap: FlexWrap,
    gap_main: f32,
) -> (Vec<(usize, usize)>, Vec<usize>) {
    let limit = if wrap == FlexWrap::Nowrap {
        f64::INFINITY
    } else {
        // A container of the size of its items has that sum rounded once to `f32`, which is
        // less than this tolerance.
        f64::from(container_main) + f64::from(container_main.abs() * f32::EPSILON)
    };

    let mut lines = Vec::new();
    let mut strut_lines = Vec::with_capacity(struts.len());
    let mut struts = struts.iter().peekable();
    let mut line_start = 0;
    let mut line_main = 0.0_f64;
    // Whether the line has an item or a strut.
    let mut occupied = false;
    for i in 0..=items.len() {
        while struts.next_if(|strut| strut.index == i).is_some() {
            if occupied && line_main > limit {
                lines.push((line_start, i));
                line_start = i;
                line_main = 0.0;
            }
            occupied = true;
            strut_lines.push(lines.len());
        }
        let Some(item) = items.get(i) else { break };
        let item_main =
            f64::from(item.hypo_main) + f64::from(item.pb_main) + f64::from(item.margin_main);
        // Include gap between items when checking overflow.
        let gap_before = if i > line_start {
            f64::from(gap_main)
        } else {
            0.0
        };
        if occupied && line_main + gap_before + item_main > limit {
            lines.push((line_start, i));
            line_start = i;
            line_main = item_main;
        } else {
            line_main += gap_before + item_main;
        }
        occupied = true;
    }
    if occupied {
        lines.push((line_start, items.len()));
    }
    (lines, strut_lines)
}

// ---------------------------------------------------------------------------
// Cross-size resolution & stretching
// ---------------------------------------------------------------------------

// Each flex item is laid out up to 3 times (collect_flex_items for content
// sizing, layout_items_cross for cross-size, position_items for final
// placement), and once more for the cross size if the container has a collapsed item.
// Items with explicit cross sizes skip the layout call here,
// reducing redundant work for deep subtrees.
pub(crate) fn layout_items_cross(
    dom: &mut EcsDom,
    items: &mut [FlexItem],
    ctx: &FlexContext,
    env: &LayoutEnv<'_>,
) {
    for item in items.iter_mut() {
        if let Some(explicit_cross) = item.preferred_cross {
            item.final_cross = explicit_cross + item.pb_cross;
            // CSS Flexbox 1 §9.4. A definite size does not determine the
            // baseline. Probe at the resolved dimensions before the line
            // reads its participants, just as for auto-sized items.
            if ctx.horizontal && item.participates_in_baseline() {
                let probe = LayoutEnv {
                    is_probe: true,
                    ..*env
                };
                relayout_item_at_position(
                    dom,
                    item,
                    ctx,
                    Point::ZERO,
                    EdgeSizes::default(),
                    &probe,
                );
            }
            continue;
        }
        let child_containing = if ctx.horizontal {
            item.final_main
        } else {
            ctx.content_width
        };
        let child_input = LayoutInput {
            item_context: elidex_layout_block::ItemContext::Independent,
            assigned: elidex_layout_block::UsedAssignment {
                content: Size {
                    width: ctx.horizontal.then_some(item.final_main),
                    height: (!ctx.horizontal).then_some(item.final_main),
                },
                // CSS Flexbox 1 §9.4 step 7 (#algo-cross-item) treats an `auto` cross size as
                // `fit-content`. On the item's block axis that is the same as `auto`, so no fit
                // is asked for there. A stretched item gets the size of its line instead.
                fit: if item.cross_is_own_inline && !item.stretches() {
                    elidex_layout_block::FitTarget::FitContent
                } else {
                    elidex_layout_block::FitTarget::None
                },
                ..Default::default()
            },
            containing: CssSize {
                width: child_containing,
                height: ctx.resolved_height,
            },
            viewport: env.viewport,
            ..LayoutInput::probe(env, ctx.item_basis(), child_containing)
        };
        let child_lb = env
            .dispatch
            .layout(dom, item.entity, &child_input)
            .layout_box;
        item.final_cross = if ctx.horizontal {
            child_lb.content.size.height + item.pb_cross
        } else {
            child_lb.content.size.width + item.pb_cross
        };
        // child_lb is used only for cross-size computation above; descendants
        // will be re-laid out at the final position in position_items.
    }
}

pub(crate) fn compute_line_cross_sizes(
    items: &[FlexItem],
    line_ranges: &[(usize, usize)],
    line_baselines: &[f32],
) -> Vec<f32> {
    line_ranges
        .iter()
        .enumerate()
        .map(|(idx, &(s, e))| {
            let normal_max = items[s..e]
                .iter()
                .map(|i| i.final_cross + i.margin_cross)
                .fold(0.0_f32, f32::max);
            let line_bl = line_baselines.get(idx).copied().unwrap_or(0.0);
            if line_bl <= 0.0 {
                return normal_max;
            }
            // CSS Flexbox §9.4: line cross size must accommodate both
            // the tallest baseline-above and tallest baseline-below portions.
            let baseline_below = items[s..e]
                .iter()
                .filter(|i| i.participates_in_baseline())
                .map(|i| (i.final_cross + i.margin_cross) - i.baseline_or_synthesized())
                .fold(0.0_f32, f32::max);
            normal_max.max(line_bl + baseline_below)
        })
        .collect()
}

pub(crate) fn stretch_items(
    items: &mut [FlexItem],
    line_ranges: &[(usize, usize)],
    line_cross_sizes: &[f32],
) {
    for (idx, &(start, end)) in line_ranges.iter().enumerate() {
        let line_cross = line_cross_sizes[idx];
        for item in &mut items[start..end] {
            if item.stretches() {
                let content = (line_cross - item.margin_cross - item.pb_cross).max(0.0);
                item.final_cross =
                    clamp_min_max(content, item.min_cross, item.max_cross) + item.pb_cross;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Positioning
// ---------------------------------------------------------------------------

/// Compute the cross-axis alignment offset for a single flex item.
///
/// Based on the item's `align-self` (resolved to `AlignItems`), returns the
/// offset within the line's cross space. For baseline alignment, `line_max_baseline`
/// is the maximum baseline among baseline-participating items in the line.
/// CSS Align 3 §4.1 distinguishes logical start, flow-start and the item's own start.
fn cross_align_offset(
    item: &FlexItem,
    ctx: &FlexContext,
    line_cross: f32,
    line_max_baseline: f32,
) -> f32 {
    debug_assert!(
        line_cross >= 0.0,
        "line_cross must be non-negative: {line_cross}"
    );
    let free = line_cross - (item.final_cross + item.margin_cross);
    let flow_start = ctx.reversed_cross();
    // CSS Flexbox §9.4: keep the shared first baseline on horizontal lines.
    if item.participates_in_baseline() && ctx.horizontal {
        return (line_max_baseline - item.baseline_or_synthesized()).max(0.0);
    }
    // CSS Align 3 §4.4: safe overflow falls back to flow-start.
    let at_far_edge = if free < 0.0
        && (item.align_safety == Some(elidex_plugin::AlignmentSafety::Safe)
            || matches!(item.align, AlignItems::Baseline | AlignItems::LastBaseline))
    {
        flow_start
    } else {
        match item.align {
            AlignItems::Start => ctx.cross_start_is_far(),
            AlignItems::End => !ctx.cross_start_is_far(),
            AlignItems::FlexEnd | AlignItems::FlowEnd => !flow_start,
            AlignItems::Center => return free / 2.0,
            // CSS Align 3 §§4.2, 9.3: safe self-start/end. Last baseline
            // uses the fallback even for potential sharing groups until
            // #11-last-baseline-alignment-missing.
            AlignItems::Baseline | AlignItems::SelfStart => item.self_start_is_far,
            AlignItems::LastBaseline | AlignItems::SelfEnd => !item.self_start_is_far,
            _ => flow_start,
        }
    };
    if at_far_edge {
        free
    } else {
        0.0
    }
}

/// Dispatch the definitive item from its margin-box origin (Flexbox §9.8).
fn relayout_item_at_position(
    dom: &mut EcsDom,
    item: &FlexItem,
    ctx: &FlexContext,
    margin_box_pos: Point,
    margin: EdgeSizes<Option<f32>>,
    env: &LayoutEnv<'_>,
) -> elidex_layout_block::LayoutOutcome {
    let item_content_width = if ctx.horizontal {
        item.final_main
    } else {
        (item.final_cross - item.pb_cross).max(0.0)
    };
    let item_content_height = if ctx.horizontal {
        (item.final_cross - item.pb_cross).max(0.0)
    } else {
        item.final_main
    };

    // CSS Flexbox 1 §9.8 (item 3): stretched items have a definite cross size
    // for their children's percentage-height resolution. Pass the resolved cross
    // size as the containing height (for row flex) or containing width (for
    // column flex).
    let stretched = item.stretches();
    let child_containing_width = if !ctx.horizontal && stretched {
        item_content_width
    } else {
        ctx.content_width
    };
    let child_containing_height = if ctx.horizontal && stretched {
        Some(item_content_height)
    } else {
        ctx.resolved_height
    };

    // Re-layout the item at its final margin-box position so
    // descendants get correct absolute coordinates.
    let child_input = LayoutInput {
        available_height_if_indefinite: None,
        basis: ctx.item_basis(),
        item_context: elidex_layout_block::ItemContext::Independent,
        assigned: elidex_layout_block::UsedAssignment {
            content: Size {
                width: Some(item_content_width),
                height: Some(item_content_height),
            },
            definite_for_percentages: Size {
                width: ctx.horizontal || stretched || item.preferred_cross.is_some(),
                height: !ctx.horizontal || stretched || item.preferred_cross.is_some(),
            },
            margin,
            ..Default::default()
        },
        containing: CssSize {
            width: child_containing_width,
            height: child_containing_height,
        },
        offset: margin_box_pos,
        font_db: env.font_db,
        depth: env.depth + 1,
        float_ctx: None,
        scroll_limits: env.scroll_limits,
        viewport: env.viewport,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: env.layout_generation,
        is_probe: env.is_probe,
    };
    env.dispatch.layout(dom, item.entity, &child_input)
}

#[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
pub(crate) fn position_items(
    dom: &mut EcsDom,
    items: &[FlexItem],
    lines: &LineGeometry,
    ctx: &FlexContext,
    env: &LayoutEnv<'_>,
) {
    let line_ranges = &lines.line_ranges;
    let line_cross_sizes = &lines.line_cross_sizes;
    let line_offsets = &lines.line_offsets;
    let container_cross = lines.container_cross;
    // CSS Flexbox §4.2: RTL flips the main-axis direction for row layouts.
    // Row + RTL → reversed, RowReverse + RTL → not reversed (double reversal).
    let reversed_main = ctx.reversed_main();
    let justify = ContentAlignment::Justify(ctx.justify, ctx.main_alignment_direction());
    let reversed_cross = ctx.reversed_cross();

    for (line_idx, &(start, end)) in line_ranges.iter().enumerate() {
        let line_items = &items[start..end];
        let line_cross = line_cross_sizes[line_idx];
        let line_bl = lines.line_baselines.get(line_idx).copied().unwrap_or(0.0);
        let cross_offset = if reversed_cross {
            container_cross - line_offsets[line_idx] - line_cross
        } else {
            line_offsets[line_idx]
        };

        let total_main_used: f32 = line_items
            .iter()
            .map(|i| i.final_main + i.pb_main + i.margin_main)
            .sum();
        // Total gap between items on the main axis.
        let total_gap = total_gap(line_items.len(), ctx.gap_main);
        let free_space = lines.container_main - total_main_used - total_gap;

        // Flex §8.1: count auto main margins. When present, they absorb free space
        // and override justify-content.
        let auto_main_count: usize = line_items
            .iter()
            .map(|i| usize::from(i.margin_main_start_auto) + usize::from(i.margin_main_end_auto))
            .sum();
        let auto_main_per = if auto_main_count > 0 && free_space > 0.0 {
            free_space / auto_main_count as f32
        } else {
            0.0
        };

        // When auto margins are present, they absorb free space; skip justify-content.
        let (mut main_cursor, justify_gap) = if auto_main_count > 0 {
            (0.0, 0.0)
        } else {
            compute_justify_offsets(
                justify.resolve(
                    super::is_reversed(ctx.direction),
                    ctx.justify_content_safety,
                    free_space,
                ),
                free_space,
                line_items.len(),
            )
        };
        // Effective gap = CSS gap + justify-content gap.
        let gap = ctx.gap_main + justify_gap;

        if reversed_main {
            main_cursor = lines.container_main - main_cursor;
        }

        for item in line_items {
            let item_outer_main = item.final_main + item.pb_main + item.margin_main;

            // Flex §8.1: compute auto margin adjustments for this item.
            let auto_margin_main_start = if item.margin_main_start_auto {
                auto_main_per
            } else {
                0.0
            };
            let auto_margin_main_end = if item.margin_main_end_auto {
                auto_main_per
            } else {
                0.0
            };
            let auto_margin_outer = auto_margin_main_start + auto_margin_main_end;

            if reversed_main {
                main_cursor -= item_outer_main + auto_margin_outer;
            }

            // Flex §8.1: cross-axis auto margins.
            let has_cross_auto = item.margin_cross_start_auto || item.margin_cross_end_auto;
            let residual = line_cross - item.final_cross - item.margin_cross;
            let cross_start = if item.margin_cross_start_auto && residual > 0.0 {
                if item.margin_cross_end_auto {
                    residual / 2.0
                } else {
                    residual
                }
            } else {
                0.0
            };
            let cross_end = if has_cross_auto {
                residual - cross_start
            } else {
                0.0
            };
            let align_offset = if has_cross_auto {
                0.0
            } else {
                cross_align_offset(item, ctx, line_cross, line_bl)
            };

            let (main_low, main_high) = if reversed_main {
                (auto_margin_main_end, auto_margin_main_start)
            } else {
                (auto_margin_main_start, auto_margin_main_end)
            };
            let (left, right, top, bottom) = if ctx.horizontal {
                (main_low, main_high, cross_start, cross_end)
            } else {
                (cross_start, cross_end, main_low, main_high)
            };
            let margin = EdgeSizes {
                left: Some(item.margin.left + left),
                right: Some(item.margin.right + right),
                top: Some(item.margin.top + top),
                bottom: Some(item.margin.bottom + bottom),
            };
            let cross = cross_offset + align_offset;
            let pos = if ctx.horizontal {
                Point::new(
                    ctx.content_origin.x + main_cursor,
                    ctx.content_origin.y + cross,
                )
            } else {
                Point::new(
                    ctx.content_origin.x + cross,
                    ctx.content_origin.y + main_cursor,
                )
            };
            relayout_item_at_position(dom, item, ctx, pos, margin, env);

            if reversed_main {
                main_cursor -= gap;
            } else {
                main_cursor += item_outer_main + auto_margin_outer + gap;
            }
        }
    }
}

// Justify-content and align-content helpers are in the `align` module.
// Baseline helpers are in the `baseline` module.
