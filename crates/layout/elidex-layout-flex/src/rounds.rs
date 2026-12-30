//! The part of the algorithm that a collapsed item repeats (CSS Flexbox 1 §9.4 step 4): from
//! the main size of the container to the sizes and offsets of the lines.

use elidex_ecs::EcsDom;
use elidex_layout_block::total_gap;
use elidex_plugin::{FlexWrap, JustifyContent};

use super::algo::{self, LayoutEnv, LineGeometry};
use super::{align, baseline, flexible_lengths, main_size, FlexContext, FlexItem};

/// What the second round has of a collapsed item.
pub(crate) struct Strut {
    /// The number of items in the second round that come before it.
    pub(crate) index: usize,
    /// The cross size of its line in the first round.
    pub(crate) size: f32,
}

/// The result of one round.
pub(crate) struct Round {
    pub(crate) lines: LineGeometry,
    /// The line of each strut.
    strut_lines: Vec<usize>,
    /// The content size on a vertical main axis, if it is needed.
    pub(crate) content_main: Option<f32>,
    /// The lines before `align-content`, and the gaps between them.
    pub(crate) content_cross: f32,
}

/// One layout round. The first one has no struts, the second one has no collapsed items.
pub(crate) fn layout_lines(
    dom: &mut EcsDom,
    items: &mut [FlexItem],
    struts: &[Strut],
    ctx: &FlexContext,
    env: &LayoutEnv<'_>,
) -> Round {
    let content_main = ctx
        .needs_content_height
        .then(|| main_size::max_content_size(items, ctx.gap_main));
    let container_main = ctx.main_sizing.used(|| content_main.unwrap_or_default());
    let (line_ranges, strut_lines) =
        algo::build_line_ranges(items, struts, container_main, ctx.wrap, ctx.gap_main);
    for &(start, end) in &line_ranges {
        flexible_lengths::resolve_flexible_lengths(
            &mut items[start..end],
            container_main,
            ctx.gap_main,
        );
    }

    algo::layout_items_cross(dom, items, ctx, env);

    let (mut line_cross_sizes, mut line_baselines): (Vec<_>, Vec<_>) = line_ranges
        .iter()
        .map(|&(start, end)| {
            let line = baseline::line_baselines(&items[start..end], ctx);
            (line.cross_size, line.groups)
        })
        .unzip();
    for (strut, &line) in struts.iter().zip(&strut_lines) {
        line_cross_sizes[line] = line_cross_sizes[line].max(strut.size);
    }

    let content_cross =
        line_cross_sizes.iter().sum::<f32>() + total_gap(line_ranges.len(), ctx.gap_cross);
    let container_cross = ctx.cross_sizing.used(|| content_cross);
    // CSS Flexbox §9.4 (#cross-sizing) step 2: a single line takes the definite container cross
    // size, or is limited by the container's minimum and maximum.
    if ctx.wrap == FlexWrap::Nowrap && line_cross_sizes.len() == 1 {
        line_cross_sizes[0] = container_cross;
    }
    #[cfg(test)]
    super::tests::LINE_SIZES.with_borrow_mut(|sizes| sizes.clone_from(&line_cross_sizes));
    let mut aligned = align::compute_align_content_offsets(
        &line_cross_sizes,
        container_cross,
        ctx.align_content,
        ctx.align_content_safety,
        ctx.wrap,
        ctx.gap_cross,
    );
    // CSS Flexbox 1 §§5.2, 8.5. Resolve the physical positions once for
    // both item placement and baseline export, after stretching the lines.
    if ctx.reversed_cross() {
        for ((offset, groups), &size) in aligned
            .offsets
            .iter_mut()
            .zip(&mut line_baselines)
            .zip(&aligned.effective_line_sizes)
        {
            *offset = container_cross - *offset - size;
            for (_, baseline) in groups {
                *baseline = size - *baseline;
            }
        }
    }
    Round {
        lines: LineGeometry {
            line_ranges,
            line_cross_sizes: aligned.effective_line_sizes,
            line_offsets: aligned.offsets,
            line_baselines,
            container_main,
            container_cross,
        },
        strut_lines,
        content_main,
        content_cross,
    }
}

/// Take the collapsed items out of `items` after the first round, and note their struts.
/// Their main size is 0, without margins that move them from the main-start edge.
pub(crate) fn take_collapsed<'a>(
    items: &mut Vec<FlexItem<'a>>,
    first: &LineGeometry,
    ctx: &FlexContext,
) -> (Vec<FlexItem<'a>>, Vec<Strut>) {
    let (mut collapsed, mut struts) = (Vec::new(), Vec::new());
    let line_sizes = first
        .line_ranges
        .iter()
        .zip(&first.line_cross_sizes)
        .flat_map(|(&(start, end), &size)| std::iter::repeat_n(size, end - start));
    for (mut item, size) in std::mem::take(items).into_iter().zip(line_sizes) {
        if !item.collapsed {
            // Flexing starts again.
            item.final_main = item.hypo_main;
            items.push(item);
            continue;
        }
        let index = items.len();
        struts.push(Strut { index, size });
        item.final_main = 0.0;
        item.margin_main = 0.0;
        item.margin_main_start_auto = false;
        item.margin_main_end_auto = false;
        if ctx.horizontal {
            (item.margin.left, item.margin.right) = (0.0, 0.0);
        } else {
            (item.margin.top, item.margin.bottom) = (0.0, 0.0);
        }
        collapsed.push(item);
    }
    (collapsed, struts)
}

/// Lay out the collapsed items: they have a box in the formatting structure (§4.4). The
/// specification gives them no position. In elidex each one is alone at the main-start edge
/// of its line.
pub(crate) fn place_collapsed(
    dom: &mut EcsDom,
    collapsed: &mut [FlexItem],
    round: &Round,
    ctx: &FlexContext,
    env: &LayoutEnv<'_>,
) {
    let of_line = |values: &[f32]| round.strut_lines.iter().map(|&line| values[line]).collect();
    let lines = LineGeometry {
        line_ranges: (0..collapsed.len()).map(|i| (i, i + 1)).collect(),
        line_cross_sizes: of_line(&round.lines.line_cross_sizes),
        line_offsets: of_line(&round.lines.line_offsets),
        // CSS Flexbox 1 §4.4: a strut retains the line size but does not
        // join the surviving items' baseline group in the second round.
        line_baselines: vec![Vec::new(); collapsed.len()],
        ..round.lines
    };
    algo::stretch_items(collapsed, &lines.line_ranges, &lines.line_cross_sizes);
    let ctx = FlexContext {
        justify: JustifyContent::FlexStart,
        ..*ctx
    };
    let placements = algo::item_placements(collapsed, &lines, &ctx);
    algo::place_items(dom, collapsed, &placements, &ctx, env);
}
