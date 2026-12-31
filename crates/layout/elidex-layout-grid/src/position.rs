//! Grid item positioning within resolved track areas.
//!
//! Handles alignment (align-items/self, justify-items/self),
//! baseline alignment, stretch, and final child layout dispatch.

use std::collections::HashMap;

use elidex_ecs::EcsDom;
use elidex_layout_block::{LayoutEnv, LayoutInput, SubgridContext};
use elidex_plugin::{
    AlignItems, AlignmentSafety, CssSize, Direction, GridTrackList, LayoutBox, Point, Size,
    WritingMode, WritingModeContext,
};

use crate::track;
use crate::GridItem;

// ---------------------------------------------------------------------------
// Subgrid helpers
// ---------------------------------------------------------------------------

/// Extract a slice of parent track sizes for a subgrid child.
fn extract_subgrid_sizes(
    parent_sizes: Option<&Vec<f32>>,
    start: usize,
    span: usize,
) -> Option<Vec<f32>> {
    parent_sizes.map(|sizes| {
        let end = start.saturating_add(span).min(sizes.len());
        sizes.get(start..end).unwrap_or_default().to_vec()
    })
}

/// Extract a slice of parent line names for a subgrid child.
///
/// Returns exactly `span + 1` entries (one per line boundary).  If the
/// parent grid has fewer names than needed, the result is padded with
/// empty vecs so that downstream merging always sees the correct count.
fn extract_subgrid_names(
    parent_names: &[Vec<String>],
    start: usize,
    span: usize,
) -> Vec<Vec<String>> {
    let expected = span.saturating_add(1);
    let start = start.min(parent_names.len());
    let end = start.saturating_add(expected).min(parent_names.len());
    let mut result = parent_names.get(start..end).unwrap_or_default().to_vec();
    // Pad with empty vecs to guarantee `span + 1` entries.
    result.resize_with(expected, Vec::new);
    result
}

/// Extract sizes and merged line names for one subgrid axis.
///
/// Returns `(None, vec![])` when the axis is not subgridded.
fn extract_axis_subgrid(
    is_subgrid: bool,
    parent_sizes: Option<&Vec<f32>>,
    parent_names: &[Vec<String>],
    start: usize,
    span: usize,
    track_list: &GridTrackList,
) -> (Option<Vec<f32>>, Vec<Vec<String>>) {
    if !is_subgrid {
        return (None, vec![]);
    }
    let sizes = extract_subgrid_sizes(parent_sizes, start, span);
    let names = extract_subgrid_names(parent_names, start, span);
    let merged = merge_line_names(&names, track_list);
    (sizes, merged)
}

/// Merge parent line names with a subgrid's own declared line names (CSS Grid L2 §2.2).
///
/// The subgrid's names augment the parent names at corresponding positions.
/// If the subgrid declares fewer names than inherited, trailing parent names are kept.
/// If the subgrid declares more names than inherited, extra names extend the list.
fn merge_line_names(parent_names: &[Vec<String>], track_list: &GridTrackList) -> Vec<Vec<String>> {
    let GridTrackList::Subgrid {
        line_names: subgrid_names,
    } = track_list
    else {
        return parent_names.to_vec();
    };
    let max_len = parent_names.len().max(subgrid_names.len());
    (0..max_len)
        .map(|i| {
            let mut merged = parent_names.get(i).cloned().unwrap_or_default();
            if let Some(sub) = subgrid_names.get(i) {
                for name in sub {
                    if !merged.contains(name) {
                        merged.push(name.clone());
                    }
                }
            }
            merged
        })
        .collect()
}

// ---------------------------------------------------------------------------
// GridPlacement
// ---------------------------------------------------------------------------

/// Grid track layout and positioning context.
pub(crate) struct GridPlacement<'a> {
    pub(crate) col_tracks: &'a [track::ResolvedTrack],
    pub(crate) row_tracks: &'a [track::ResolvedTrack],
    pub(crate) col_positions: &'a [f32],
    pub(crate) row_positions: &'a [f32],
    pub(crate) content_origin: Point,
    /// Container inline-axis size (CSS Writing Modes §6.3, used for RTL mirroring).
    pub(crate) container_inline_size: f32,
    pub(crate) block_extent: f32,
    pub(crate) direction: Direction,
    /// Subgrid context for passing parent track sizes to subgrid children.
    pub(crate) subgrid_ctx: Option<&'a SubgridContext>,
    /// Container's writing mode (CSS Writing Modes §6.3).
    pub(crate) writing_mode: WritingMode,
    /// The flow the container has as its items' containing block. `direction` places the
    /// tracks and is the container's own.
    pub(crate) item_flow: WritingModeContext,
}

// ---------------------------------------------------------------------------
// position_items
// ---------------------------------------------------------------------------

impl GridPlacement<'_> {
    /// Map logical lines to physical edges before filling auto sides
    /// from the padding box (CSS Grid 2 §10.1).
    ///
    /// The edges are distances from the content origin, which is added to the finished
    /// area, so that its size is not rounded at the size of the grid's position.
    pub(super) fn abspos_area(
        &self,
        columns: (Option<f32>, Option<f32>),
        rows: (Option<f32>, Option<f32>),
        content: elidex_plugin::Rect,
        padding: elidex_plugin::EdgeSizes,
    ) -> elidex_plugin::Rect {
        let physical = |(start, end): (Option<f32>, Option<f32>), extent: f32, reversed: bool| {
            if reversed {
                (end.map(|x| extent - x), start.map(|x| extent - x))
            } else {
                (start, end)
            }
        };
        let inline = physical(
            columns,
            self.container_inline_size,
            self.direction == Direction::Rtl,
        );
        let block = physical(
            rows,
            self.block_extent,
            self.writing_mode == WritingMode::VerticalRl,
        );
        let ((left, right), (top, bottom)) = if self.writing_mode.is_horizontal() {
            (inline, block)
        } else {
            (block, inline)
        };
        let mut area = content.expand(padding);
        if left.is_some() || right.is_some() {
            let left = left.unwrap_or(-padding.left);
            let right = right.unwrap_or(content.size.width + padding.right);
            area.origin.x = content.origin.x + left;
            area.size.width = (right - left).max(0.);
        }
        if top.is_some() || bottom.is_some() {
            let top = top.unwrap_or(-padding.top);
            let bottom = bottom.unwrap_or(content.size.height + padding.bottom);
            area.origin.y = content.origin.y + top;
            area.size.height = (bottom - top).max(0.);
        }
        area
    }

    fn area(&self, item: &GridItem) -> elidex_plugin::Rect {
        let (col, cols, row, rows) = (item.col_start, item.col_span, item.row_start, item.row_span);
        let is_rtl = self.direction == Direction::Rtl;
        let is_horizontal_wm = self.writing_mode.is_horizontal();
        let col_pos = self.col_positions.get(col).copied().unwrap_or(0.);
        let col_size = cell_span_size(self.col_tracks, self.col_positions, col, cols);
        let row_pos = self.row_positions.get(row).copied().unwrap_or(0.);
        let row_size = cell_span_size(self.row_tracks, self.row_positions, row, rows);
        let (area_x, area_y, area_width, area_height) = if is_horizontal_wm {
            // RTL: mirror column position so columns flow right-to-left.
            let area_x = if is_rtl {
                self.container_inline_size - col_pos - col_size
            } else {
                col_pos
            };
            (area_x, row_pos, col_size, row_size)
        } else {
            // Vertical: columns → Y (inline axis), rows → X (block axis).
            let area_y = if is_rtl {
                self.container_inline_size - col_pos - col_size
            } else {
                col_pos
            };
            let x = if self.writing_mode == WritingMode::VerticalRl {
                self.block_extent - row_pos - row_size
            } else {
                row_pos
            };
            (x, area_y, row_size, col_size)
        };

        elidex_plugin::Rect::from_origin_size(
            Point::new(
                self.content_origin.x + area_x,
                self.content_origin.y + area_y,
            ),
            Size::new(area_width, area_height),
        )
    }
}

/// CSS Grid 2 §9. Slice once in the parent axes, then map to the child's axes.
pub(super) fn child_subgrid(
    context: Option<&SubgridContext>,
    horizontal: bool,
    item: &GridItem,
    child_style: &elidex_plugin::ComputedStyle,
) -> Option<SubgridContext> {
    if let Some(parent) = context.filter(|_| item.is_subgrid_cols || item.is_subgrid_rows) {
        let parallel = horizontal == child_style.writing_mode.is_horizontal();
        let (child_col_sizes, child_col_names) = extract_axis_subgrid(
            item.is_subgrid_cols,
            parent.col_sizes.as_ref(),
            &parent.col_line_names,
            item.col_start,
            item.col_span,
            if parallel {
                &child_style.grid_template_columns
            } else {
                &child_style.grid_template_rows
            },
        );
        let (child_row_sizes, child_row_names) = extract_axis_subgrid(
            item.is_subgrid_rows,
            parent.row_sizes.as_ref(),
            &parent.row_line_names,
            item.row_start,
            item.row_span,
            if parallel {
                &child_style.grid_template_rows
            } else {
                &child_style.grid_template_columns
            },
        );
        let mut context = SubgridContext {
            col_sizes: child_col_sizes,
            row_sizes: child_row_sizes,
            col_line_names: child_col_names,
            row_line_names: child_row_names,
            col_gap: parent.col_gap,
            row_gap: parent.row_gap,
        };
        if !parallel {
            std::mem::swap(&mut context.col_sizes, &mut context.row_sizes);
            std::mem::swap(&mut context.col_line_names, &mut context.row_line_names);
            std::mem::swap(&mut context.col_gap, &mut context.row_gap);
        }
        Some(context)
    } else {
        None
    }
}

fn item_baseline(lb: &LayoutBox, x_axis: bool) -> f32 {
    if x_axis {
        lb.margin.left
            + lb.border.left
            + lb.padding.left
            + lb.first_baseline
                .unwrap_or(lb.content.size.width + lb.padding.right + lb.border.right)
    } else {
        lb.margin.top
            + lb.border.top
            + lb.padding.top
            + lb.first_baseline
                .unwrap_or(lb.content.size.height + lb.padding.bottom + lb.border.bottom)
    }
}

pub(super) fn area_input<'a>(
    dom: &mut EcsDom,
    item: &GridItem,
    env: &LayoutEnv<'a>,
    owner_flow: WritingModeContext,
    origin: Point,
    inline: f32,
    block: Option<f32>,
) -> (LayoutInput<'a>, elidex_layout_block::block::GridItemSizing) {
    let is_horizontal_wm = owner_flow.is_horizontal();
    let (width, height) = if is_horizontal_wm {
        (Some(inline), block)
    } else {
        (block, Some(inline))
    };
    let area = CssSize {
        width: width.unwrap_or(0.),
        height,
    };
    // HTML §15.5.3: "For the purpose of the 'normal' keyword of the 'align-self' property" a
    // button is as a replaced element. For `justify-self` it is so only where it has a natural
    // size: another box is stretched (CSS Align 3 §6.1).
    let natural = elidex_layout_block::get_intrinsic_size(dom, item.entity);
    let item_style = item.style(dom);
    let fits_content =
        elidex_layout_block::helpers::is_button_with_formatter(dom, item.entity, &item_style);
    let inline_stretch = item.justify == AlignItems::Stretch
        || (item.justify == AlignItems::Normal && (natural.is_none() || fits_content));
    let block_stretch = item.align == AlignItems::Stretch
        || (item.align == AlignItems::Normal && natural.is_none());
    let physical_axes = |inline, block| {
        if is_horizontal_wm {
            Size {
                width: inline,
                height: block,
            }
        } else {
            Size {
                width: block,
                height: inline,
            }
        }
    };
    let basis = elidex_layout_block::PercentageBasis::new(width, height, owner_flow);
    let mut sizing = elidex_layout_block::block::GridItemSizing {
        stretch: physical_axes(inline_stretch, block_stretch),
        subgridded: item.subgridded(is_horizontal_wm),
        inner_inline: elidex_layout_block::IntrinsicSizes::default(),
        replaced: natural.is_some() && !fits_content,
        measured: Size {
            width: None,
            height: None,
        },
    };
    // The content is measured only where `resolve` reads it.
    if let Some(text) = &item.text {
        sizing.inner_inline = text.sizes;
    } else if sizing.uses_inner_inline(&item_style, &basis) {
        #[cfg(test)]
        crate::tests::count_call(crate::tests::Call::Inner);
        sizing.inner_inline = elidex_layout_block::intrinsic::content_sizes(
            dom,
            item.entity,
            basis.size,
            &env.deeper(),
        );
    }
    let prelim_input = LayoutInput {
        item_context: elidex_layout_block::ItemContext::GridArea(sizing),
        containing: area,
        offset: origin,
        ..LayoutInput::probe(env, basis, area.width)
    };
    (prelim_input, sizing)
}

fn measure_in_area<'a>(
    dom: &mut EcsDom,
    item: &GridItem,
    env: &LayoutEnv<'a>,
    rect: elidex_plugin::Rect,
    subgrid: Option<&SubgridContext>,
    owner_flow: WritingModeContext,
    style: &elidex_plugin::ComputedStyle,
) -> (LayoutInput<'a>, LayoutBox) {
    let horizontal = owner_flow.is_horizontal();
    let (inline, block, dims) = if horizontal {
        (
            rect.size.width,
            rect.size.height,
            [&style.height, &style.min_height, &style.max_height],
        )
    } else {
        (
            rect.size.height,
            rect.size.width,
            [&style.width, &style.min_width, &style.max_width],
        )
    };
    let (prelim_input, sizing) =
        area_input(dom, item, env, owner_flow, rect.origin, inline, Some(block));
    // The column span already governed inline sizing during row measurement.
    // Only reuse the box when a definite row cannot change its block size.
    let cached = item.row_measurement.as_ref().filter(|(span, _)| {
        span.to_bits() == inline.to_bits()
            && subgrid.is_none()
            && !dims.iter().any(|dim| dim.depends_on_percentage())
            && (!dims[0].is_auto()
                || prelim_input
                    .resolve_item(style)
                    .assigned
                    .axis(!horizontal)
                    .used
                    .is_none())
    });
    let mut prelim_lb = if let Some((_, lb)) = cached {
        lb.clone()
    } else {
        #[cfg(test)]
        crate::tests::count_call(crate::tests::Call::Preliminary);
        elidex_layout_block::items::layout_item(
            dom,
            item.entity,
            item.text.as_deref(),
            &LayoutInput {
                subgrid,
                ..prelim_input
            },
            env.dispatch,
        )
        .layout_box
    };
    let sizing = elidex_layout_block::block::GridItemSizing {
        measured: Size {
            width: Some(prelim_lb.content.size.width),
            height: Some(prelim_lb.content.size.height),
        },
        ..sizing
    };
    // Natural block size is known only after layout. Resolve its auto margins
    // before using the margin box as the alignment subject.
    let measured = LayoutInput {
        item_context: elidex_layout_block::ItemContext::GridArea(sizing),
        ..prelim_input
    }
    .resolve_item(style);
    prelim_lb.margin = measured.assigned.margins(prelim_lb.margin);
    (measured, prelim_lb)
}

#[cfg(test)]
thread_local! { pub(super) static FORCE_MEASURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

fn can_start_without_measurement(item: &GridItem) -> bool {
    #[cfg(test)]
    if FORCE_MEASURE.get() {
        return false;
    }
    let start = |value| {
        matches!(
            value,
            AlignItems::Start | AlignItems::Normal | AlignItems::Stretch
        )
    };
    !item.has_auto_margin
        && !item.is_subgrid_cols
        && !item.is_subgrid_rows
        && start(item.align)
        && start(item.justify)
}

/// CSS Grid 2 §11.2: an item at the physical start needs no extra
/// measurement for alignment. Reversed or scroll-limited edges may need
/// the margin box, unless the assignment fills the area exactly.
fn start_input<'a>(
    dom: &mut EcsDom,
    item: &GridItem,
    placement: &GridPlacement<'_>,
    env: &LayoutEnv<'a>,
    rect: elidex_plugin::Rect,
) -> Option<LayoutInput<'a>> {
    use elidex_layout_block::ScrollEdge;
    if !can_start_without_measurement(item) {
        return None;
    }
    let style = item.style(dom);
    let mode = placement.writing_mode;
    let (inline, block) = if mode.is_horizontal() {
        (rect.size.width, rect.size.height)
    } else {
        (rect.size.height, rect.size.width)
    };
    let (input, _) = area_input(
        dom,
        item,
        env,
        placement.item_flow,
        rect.origin,
        inline,
        Some(block),
    );
    let input = input.resolve_item(&style);
    if mode == WritingMode::VerticalRl
        || placement.direction == Direction::Rtl
        || matches!(env.scroll_limits.x, Some(ScrollEdge::High(_)))
        || matches!(env.scroll_limits.y, Some(ScrollEdge::High(_)))
    {
        let padding = elidex_layout_block::resolve_padding(&style, inline);
        let border = elidex_layout_block::sanitize_border(&style);
        let margin = input.assigned.resolved_margins(&style, inline);
        let width = input.assigned.axis(true).used?
            + padding.horizontal()
            + border.horizontal()
            + margin.horizontal();
        let height = input.assigned.axis(false).used?
            + padding.vertical()
            + border.vertical()
            + margin.vertical();
        if Size::new(width, height) != rect.size {
            return None;
        }
    }
    Some(LayoutInput {
        viewport: None,
        layout_generation: env.layout_generation,
        probe: env.probe,
        ..input
    })
}

/// Position each item within its grid area and perform final layout.
///
/// Returns the grid container's first baseline (CSS Grid 2 §11.6).
#[allow(clippy::too_many_lines)]
pub(crate) fn position_items(
    dom: &mut EcsDom,
    items: &[GridItem],
    placement: &GridPlacement<'_>,
    env: &LayoutEnv<'_>,
) -> Option<f32> {
    let is_rtl = placement.direction == Direction::Rtl;
    let is_horizontal_wm = placement.writing_mode.is_horizontal();
    let measure = |dom: &mut EcsDom, item: &GridItem, rect| {
        let style = item.style(dom);
        let subgrid = child_subgrid(
            placement.subgrid_ctx,
            placement.writing_mode.is_horizontal(),
            item,
            &style,
        );
        let (input, lb) = measure_in_area(
            dom,
            item,
            env,
            rect,
            subgrid.as_ref(),
            placement.item_flow,
            &style,
        );
        (input, lb, subgrid)
    };
    let mut baseline_items = HashMap::new();

    // Per-row/column baseline sharing groups (CSS Align 3 §9.2).
    let mut row_baselines: HashMap<usize, BaselineGroup> = HashMap::new();
    let mut col_baselines: HashMap<usize, BaselineGroup> = HashMap::new();

    // A spanning item shares the first track it occupies (CSS Align 3 §9.2).
    for item in items {
        let align_bl = item.align == AlignItems::Baseline;
        let justify_bl = item.justify == AlignItems::Baseline;
        if !align_bl && !justify_bl {
            continue;
        }
        let measured = measure(dom, item, placement.area(item));
        if align_bl {
            row_baselines
                .entry(item.row_start)
                .or_default()
                .add(item_baseline(&measured.1, !is_horizontal_wm));
        }
        if justify_bl {
            col_baselines
                .entry(item.col_start)
                .or_default()
                .add(item_baseline(&measured.1, is_horizontal_wm));
        }
        baseline_items.insert(item.entity, measured);
    }

    // CSS Grid 2 §11.6, CSS Align 3 §9.1. LayoutBox exposes the first
    // baseline from the physical top. The Y axis runs through rows in
    // horizontal writing and columns in vertical writing. There are no
    // last-baseline groups yet (#11-last-baseline-alignment-missing).
    let mut first = None;
    let mut place = |dom: &mut EcsDom, item: &GridItem, input: &LayoutInput<'_>, top: f32| {
        #[cfg(test)]
        crate::tests::count_call(crate::tests::Call::Final);
        let lb = elidex_layout_block::items::layout_item(
            dom,
            item.entity,
            item.text.as_deref(),
            input,
            env.dispatch,
        )
        .layout_box;
        let (track, cell, alignment) = if is_horizontal_wm {
            (item.row_start, item.col_start, item.align)
        } else {
            (item.col_start, item.row_start, item.justify)
        };
        // In the first occupied track prefer a participant, then a natural
        // baseline, then synthesis. Auto margins already cancel participation.
        // Ties within a cell retain order-modified document order.
        let source = match (alignment, lb.first_baseline) {
            (AlignItems::Baseline, _) => BaselineSource::Participant,
            (_, Some(_)) => BaselineSource::Natural,
            (_, None) => BaselineSource::Synthesized,
        };
        let key = (track, source, cell);
        if first.is_none_or(|(best, _)| key < best) {
            first = Some((key, top + item_baseline(&lb, false)));
        }
    };

    for item in items {
        // Compute the grid area rectangle.
        // CSS Grid §7.1: column tracks = inline axis, row tracks = block axis.
        // In horizontal: column → X, row → Y.
        // In vertical: column → Y (inline axis), row → X (block axis).
        let rect = placement.area(item);
        // Add the local alignment offset only after subtracting page
        // origins, so a fractional baseline survives a page translation.
        let area_top = rect.origin.y - placement.content_origin.y;
        if let Some(input) = start_input(dom, item, placement, env, rect) {
            place(dom, item, &input, area_top);
            continue;
        }
        let (area_width, area_height) = (rect.size.width, rect.size.height);
        let (col_size, row_size) = if is_horizontal_wm {
            (area_width, area_height)
        } else {
            (area_height, area_width)
        };
        // Grid 2 §§6.1–6.2: tracks establish the containing block. The item
        // formatter fits its content box in that area before alignment.
        let (measured, prelim_lb, subgrid) = baseline_items
            .remove(&item.entity)
            .unwrap_or_else(|| measure(dom, item, rect));
        let outer = prelim_lb.margin_box().size;
        let (outer_inline, outer_block) = if is_horizontal_wm {
            (outer.width, outer.height)
        } else {
            (outer.height, outer.width)
        };
        let block_reversed = placement.writing_mode == WritingMode::VerticalRl;
        let axis = |horizontal: bool,
                    reversed,
                    value,
                    safety,
                    free,
                    extent,
                    group: Option<&BaselineGroup>| {
            let shared_offset = group
                .filter(|b| b.members > 1 && value == AlignItems::Baseline)
                .map(|b| (b.maximum - item_baseline(&prelim_lb, horizontal)).max(0.));
            let (requested, safety) = alignment_offset(
                value,
                safety,
                free,
                item.self_flow.start_is_far(horizontal) != reversed,
                shared_offset,
            );
            place_axis(
                requested,
                free,
                extent,
                reversed,
                safety,
                if horizontal {
                    rect.origin.x
                } else {
                    rect.origin.y
                },
                if horizontal {
                    env.scroll_limits.x
                } else {
                    env.scroll_limits.y
                },
            )
        };
        let block_offset = axis(
            !is_horizontal_wm,
            block_reversed,
            item.align,
            item.block_safety,
            row_size - outer_block,
            outer_block,
            row_baselines.get(&item.row_start),
        );
        let inline_offset = axis(
            is_horizontal_wm,
            is_rtl,
            item.justify,
            item.inline_safety,
            col_size - outer_inline,
            outer_inline,
            col_baselines.get(&item.col_start),
        );
        let (x_offset, y_offset) = if is_horizontal_wm {
            (inline_offset, block_offset)
        } else {
            (block_offset, inline_offset)
        };

        // Place the same resolved item whose margin box was aligned above.
        let final_input = LayoutInput {
            offset: Point::new(rect.origin.x + x_offset, rect.origin.y + y_offset),
            viewport: None,
            layout_generation: env.layout_generation,
            probe: env.probe,
            subgrid: subgrid.as_ref(),
            ..measured
        };
        place(dom, item, &final_input, area_top + y_offset);
    }
    first.map(|(_, baseline)| baseline)
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum BaselineSource {
    Participant,
    Natural,
    Synthesized,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Compute the pixel size of a span of tracks.
///
/// Gaps between spanned tracks are included naturally because track positions
/// already account for gaps.
pub(super) fn cell_span_size(
    tracks: &[track::ResolvedTrack],
    positions: &[f32],
    start: usize,
    span: usize,
) -> f32 {
    if tracks.is_empty() || start >= tracks.len() {
        return 0.0;
    }
    let end = start.saturating_add(span).min(tracks.len());
    let start_pos = positions.get(start).copied().unwrap_or(0.0);
    let last = end.saturating_sub(1);
    let end_pos = positions.get(last).copied().unwrap_or(start_pos)
        + tracks.get(last).map_or(0.0, |t| t.size);
    // Include gaps between spanned tracks but not the gap after the last track.
    end_pos - start_pos
}

#[derive(Default)]
struct BaselineGroup {
    maximum: f32,
    members: usize,
}

impl BaselineGroup {
    fn add(&mut self, baseline: f32) {
        self.maximum = self.maximum.max(baseline);
        self.members += 1;
    }
}

/// CSS Align 3 §§4.1, 4.2, 9.3. Last baseline falls back even in a
/// potential sharing group until #11-last-baseline-alignment-missing.
fn alignment_offset(
    value: AlignItems,
    safety: Option<AlignmentSafety>,
    free: f32,
    opposite: bool,
    shared: Option<f32>,
) -> (f32, Option<AlignmentSafety>) {
    let (value, safety) = match value {
        AlignItems::Baseline => {
            if let Some(offset) = shared {
                return (offset, safety);
            }
            (AlignItems::SelfStart, Some(AlignmentSafety::Safe))
        }
        AlignItems::LastBaseline => (AlignItems::SelfEnd, Some(AlignmentSafety::Safe)),
        _ => (value, safety),
    };
    let offset = match value {
        AlignItems::Center => free / 2.,
        AlignItems::End => free,
        AlignItems::SelfStart if opposite => free,
        AlignItems::SelfEnd if !opposite => free,
        _ => 0.,
    };
    (offset, safety)
}

/// Map a signed logical margin-box offset to the physical low edge.
fn place_axis(
    requested: f32,
    free: f32,
    extent: f32,
    reversed: bool,
    safety: Option<elidex_plugin::AlignmentSafety>,
    origin: f32,
    limit: Option<elidex_layout_block::ScrollEdge>,
) -> f32 {
    let logical = if free < 0.0 && safety == Some(elidex_plugin::AlignmentSafety::Safe) {
        0.0
    } else {
        requested
    };
    let physical = if reversed { free - logical } else { logical };
    if free < 0.0 && safety.is_none() {
        if let Some(edge) = limit {
            // Limit only the overflow introduced by alignment; the area itself can overflow.
            return match edge {
                elidex_layout_block::ScrollEdge::Low(low) => physical.max((low - origin).min(0.0)),
                elidex_layout_block::ScrollEdge::High(high) => {
                    physical.min((high - origin - extent).max(free))
                }
            };
        }
    }
    physical
}
