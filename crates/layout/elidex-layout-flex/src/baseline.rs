//! The baselines of the items of a line and of the container (CSS Flexbox 1 §§8.3, 8.5, 9.4). The
//! functions take what the items answered and send no request.

use elidex_layout_block::{baseline_compatible, LayoutOutcome};
use elidex_plugin::{AlignItems, WritingMode};

use super::algo::{ItemPlacement, LineGeometry};
use super::{FlexContext, FlexItem};

/// The items of a line that share a baseline (CSS Align 3 §9.2), by the writing mode of the first
/// of them, and that baseline as a distance from an edge of the line.
pub(crate) type BaselineGroup = (WritingMode, f32);

/// Whether the container reads the baseline of `item` when it measures it: the item is aligned by
/// it (CSS Flexbox 1 §8.3; §9.6 step 2 leaves out `auto` cross margins), and the main axis is
/// horizontal, since an answer is the baseline of a horizontal line.
pub(crate) fn read_at_measuring(item: &FlexItem, ctx: &FlexContext) -> bool {
    participates(item, AlignItems::Baseline, ctx)
}

/// Whether `item` is aligned by the baseline that `preference` names, along a horizontal main axis.
fn participates(item: &FlexItem, preference: AlignItems, ctx: &FlexContext) -> bool {
    ctx.horizontal
        && item.align == preference
        && !item.margin_cross_start_auto
        && !item.margin_cross_end_auto
}

/// The distance from the top margin edge of a box to the baseline it answered, across the edges
/// that came with the answer: collapsed borders of a table differ from its style.
pub(crate) fn answered_baseline(margin_top: f32, outcome: &LayoutOutcome) -> Option<f32> {
    let answer = &outcome.layout_box;
    answer
        .first_baseline
        .map(|baseline| margin_top + answer.border.top + answer.padding.top + baseline)
}

/// What the baselines of its items make of one line.
pub(crate) struct LineBaselines {
    /// In the order of their first items; empty if no item is aligned by its baseline. The
    /// distances are those from the cross-start edge of the line, where the item with the largest
    /// one is flush (CSS Flexbox 1 §8.3).
    pub(crate) groups: Vec<BaselineGroup>,
    /// The size of the line (§9.4 steps 2.1 to 2.3).
    pub(crate) cross_size: f32,
}

pub(crate) fn line_baselines(line: &[FlexItem], ctx: &FlexContext) -> LineBaselines {
    let mut cross_size = 0.0_f32;
    // The largest distances above and below the baseline of each group. They have a sign.
    let mut groups: Vec<(WritingMode, f32, f32)> = Vec::new();
    for item in line {
        let outer = item.final_cross + item.margin_cross;
        let aligned = read_at_measuring(item, ctx);
        if aligned {
            let above = item.baseline_or_synthesized();
            let below = outer - above;
            match groups
                .iter_mut()
                .find(|group| baseline_compatible(group.0, item.writing_mode))
            {
                Some(group) => {
                    group.1 = group.1.max(above);
                    group.2 = group.2.max(below);
                }
                None => groups.push((item.writing_mode, above, below)),
            }
        }
        // §9.4 step 2.1 collects an item only if its inline axis is parallel to the main axis.
        // Any other one counts by its outer size (step 2.2).
        if !aligned || item.cross_is_own_inline {
            cross_size = cross_size.max(outer);
        }
    }
    for &(mode, above, below) in &groups {
        if mode.is_horizontal() {
            cross_size = cross_size.max(above + below);
        }
    }
    let far = ctx.reversed_cross();
    LineBaselines {
        groups: groups
            .into_iter()
            .map(|(mode, above, below)| (mode, if far { below } else { above }))
            .collect(),
        cross_size,
    }
}

/// The shared baseline of the group of boxes in the writing mode `mode`.
pub(crate) fn group_baseline(groups: &[BaselineGroup], mode: WritingMode) -> Option<f32> {
    groups
        .iter()
        .find(|group| baseline_compatible(group.0, mode))
        .map(|group| group.1)
}

/// The first line that has an item: one with nothing but struts gives no baseline.
fn first_line(lines: &LineGeometry) -> Option<usize> {
    lines
        .line_ranges
        .iter()
        .position(|&(start, end)| start < end)
}

/// The shared baseline that the container takes from its startmost line, from the top of its
/// content box (CSS Flexbox 1 §8.5, main-axis step 1). It has one where its inline axis is its main
/// axis; in a vertical writing mode it would be that of a vertical line.
///
/// The specification has one shared baseline in a line. Of several groups elidex takes the one that
/// is compatible with the container, and else the first.
pub(crate) fn shared_baseline(lines: &LineGeometry, ctx: &FlexContext) -> Option<f32> {
    if !ctx.horizontal || !ctx.writing_mode.is_horizontal() {
        return None;
    }
    let line = first_line(lines)?;
    let groups = &lines.line_baselines[line];
    let baseline =
        group_baseline(groups, ctx.writing_mode).or_else(|| groups.first().map(|group| group.1))?;
    Some(lines.line_offsets[line] + baseline)
}

/// The items that the baseline of the container can come from if none is shared, in the order to
/// ask them, and the value if none of them has a baseline.
pub(crate) struct Sources {
    pub(crate) order: Vec<usize>,
    /// The bottom border edge of the first of them, from the top of the container's content box.
    pub(crate) synthesized: Option<f32>,
}

/// CSS Flexbox 1 §8.5: the items of the first line of a row, only those aligned by their last
/// baselines if there are any (main-axis step 2) and else all (steps 3 and 4), or the first item of a
/// column (cross-axis step 1). A container in a vertical writing mode has no horizontal baseline, and
/// one without items has none at all.
///
/// Items aligned by their last baselines stand at the end of the line, and an item answers its first
/// baseline: `#11-last-baseline-alignment-missing`.
pub(crate) fn sources(
    items: &[FlexItem],
    placements: &[ItemPlacement],
    lines: &LineGeometry,
    ctx: &FlexContext,
) -> Sources {
    let line = first_line(lines).filter(|_| ctx.writing_mode.is_horizontal());
    let Some((start, end)) = line.map(|line| lines.line_ranges[line]) else {
        return Sources {
            order: Vec::new(),
            synthesized: None,
        };
    };
    let mut order: Vec<usize> = (start..end)
        .filter(|&index| participates(&items[index], AlignItems::LastBaseline, ctx))
        .collect();
    if order.is_empty() {
        order.extend(start..if ctx.horizontal { end } else { start + 1 });
    }
    let first = order[0];
    let height = if ctx.horizontal {
        items[first].final_cross
    } else {
        items[first].final_main + items[first].pb_main
    };
    Sources {
        synthesized: Some(top(&placements[first], ctx) + height),
        order,
    }
}

/// The top border edge of a placed item, from the top of the container's content box.
fn top(placement: &ItemPlacement, ctx: &FlexContext) -> f32 {
    placement.position.y - ctx.content_origin.y + placement.margin.top.unwrap_or_default()
}

/// The first baseline of the container. `outcomes` has what each item answered at its place.
pub(crate) fn container_baseline(
    items: &[FlexItem],
    placements: &[ItemPlacement],
    outcomes: &[Option<LayoutOutcome>],
    lines: &LineGeometry,
    ctx: &FlexContext,
) -> Option<f32> {
    shared_baseline(lines, ctx).or_else(|| {
        let sources = sources(items, placements, lines, ctx);
        let answered = |&index: &usize| {
            debug_assert!(outcomes[index].is_some(), "a source was laid out");
            answered_baseline(top(&placements[index], ctx), outcomes[index].as_ref()?)
        };
        sources
            .order
            .iter()
            .find_map(answered)
            .or(sources.synthesized)
    })
}
