//! Helper functions for grid layout: item collection, measurement,
//! track definitions, content distribution, abs-pos containing blocks,
//! and intrinsic sizing.

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::AxisSizing,
    block_pb,
    content_alignment::{ContentAlignment, ContentDistribution},
    effective_align, inline_pb, resolve_gap, sanitize_border, sanitize_padding, FormattingDispatch,
    LayoutEnv, LayoutInput, SizeOrigin, UsedAssignment,
};
use elidex_plugin::{
    AlignItems, AlignmentSafety, ComputedStyle, CssSize, Display, EdgeSizes, GridAutoFlow,
    GridLine, JustifyItems, JustifySelf, LayoutBox, Rect, Size, TrackBreadth, TrackSize,
    WritingModeContext,
};

use elidex_layout_block::block::resolve_margin;
use elidex_plugin::TrackRepeat;

/// Axis-specific grid track info for abs-pos containing block resolution.
pub(crate) struct GridAxisInfo<'a> {
    pub(crate) name_map: &'a placement::LineNameMap,
    pub(crate) explicit_count: usize,
}

use crate::placement;
use crate::track;
use crate::GridItem;

// ---------------------------------------------------------------------------
// Item collection
// ---------------------------------------------------------------------------

/// Write each item's blockified `display` (CSS Grid 2 §6.1) back to its style. Layout does
/// this and the grid measure does not; BX-2b removes the write from layout too.
pub(crate) fn blockify_item_styles(dom: &mut EcsDom, items: &[GridItem]) {
    for item in items {
        let Some(mut style) = elidex_layout_block::try_get_style(dom, item.entity) else {
            continue;
        };
        let blockified = style.display.blockify();
        if blockified != style.display {
            style.display = blockified;
            let _ = dom.world_mut().insert_one(item.entity, style);
        }
    }
}

/// Collect grid items from children, skipping `display:none` and text nodes.
pub(crate) fn collect_grid_items(
    dom: &EcsDom,
    children: &[Entity],
    container_style: &ComputedStyle,
) -> Vec<GridItem> {
    let mut items = Vec::new();
    for (i, &child) in children.iter().enumerate() {
        // #11-intrinsic-contribution-producer: visible text still needs an anonymous grid item.
        // Absolutely positioned grid children are removed from grid layout.
        let Some(mut child_style) = elidex_layout_block::try_get_style(dom, child)
            .filter(|style| elidex_layout_block::helpers::is_container_item(Some(style)))
        else {
            continue;
        };

        // Grid §6.1: blockify grid items. The collector classifies on its local copy and
        // writes no style; `layout_grid` writes the blockified `display` back
        // (`blockify_item_styles`), so the grid measure writes none.
        child_style.display = child_style.display.blockify();

        let align = effective_align(child_style.align_self, container_style.align_items);
        let justify = effective_justify(child_style.justify_self, container_style.justify_items);

        // Detect subgrid (CSS Grid Level 2 §2).
        let child_is_grid = matches!(child_style.display, Display::Grid | Display::InlineGrid);
        let is_subgrid_cols = child_is_grid && child_style.grid_template_columns.is_subgrid();
        let is_subgrid_rows = child_is_grid && child_style.grid_template_rows.is_subgrid();

        // Grid 2 §11.2: an auto margin on the alignment axis removes
        // this item from baseline sharing, including baseline displacement.
        let auto_x = child_style.margin_left.is_auto() || child_style.margin_right.is_auto();
        let auto_y = child_style.margin_top.is_auto() || child_style.margin_bottom.is_auto();
        let (auto_inline, auto_block) = if container_style.writing_mode.is_horizontal() {
            (auto_x, auto_y)
        } else {
            (auto_y, auto_x)
        };

        let (is_subgrid_cols, is_subgrid_rows) = if child_style.writing_mode.is_horizontal()
            == container_style.writing_mode.is_horizontal()
        {
            (is_subgrid_cols, is_subgrid_rows)
        } else {
            (is_subgrid_rows, is_subgrid_cols)
        };
        let (align, block_safety) = grid_alignment(
            align,
            is_subgrid_rows,
            auto_block,
            if child_style.align_self == elidex_plugin::AlignSelf::Auto {
                container_style.align_items_safety
            } else {
                child_style.align_self_safety
            },
        );
        let (justify, inline_safety) = grid_alignment(
            justify,
            is_subgrid_cols,
            auto_inline,
            if child_style.justify_self == JustifySelf::Auto {
                container_style.justify_items_safety
            } else {
                child_style.justify_self_safety
            },
        );
        items.push(GridItem {
            row_measurement: None,
            entity: child,
            source_order: i,
            order: child_style.order,
            row_start: 0,
            col_start: 0,
            row_span: 1,
            col_span: 1,
            grid_row_start: child_style.grid_row_start.clone(),
            grid_row_end: child_style.grid_row_end.clone(),
            grid_column_start: child_style.grid_column_start.clone(),
            grid_column_end: child_style.grid_column_end.clone(),
            margin: EdgeSizes::default(),
            pb: EdgeSizes::default(),
            inline_safety,
            block_safety,
            align,
            justify,
            has_auto_margin: auto_x || auto_y,
            self_flow: WritingModeContext::new(child_style.writing_mode, child_style.direction),
            content_size: Size::ZERO,
            min_content_size: Size::ZERO,
            is_subgrid_cols,
            is_subgrid_rows,
        });
    }
    items
}

// ---------------------------------------------------------------------------
// Content measurement
// ---------------------------------------------------------------------------

/// Measure each item's content size via a preliminary layout.
///
/// `parent_subgrid` is the parent's `SubgridContext`, passed through to subgrid
/// items during min/max-content probes so nested subgrids receive parent track
/// sizes (CSS Grid Level 2 §2).
pub(crate) fn measure_item_content(
    dom: &mut EcsDom,
    items: &mut [GridItem],
    container_inline: f32,
    (rows, row_gap): (&[Option<f32>], f32),
    owner_flow: WritingModeContext,
    input: &LayoutInput<'_>,
    dispatch: FormattingDispatch,
) {
    // CSS Grid 2 §12.1 step 1: the space in the block axis is that of the rows, each with its
    // definite maximum. A row without one is infinite there; here the size of the grid stands for
    // it, so that the lines of a vertical item end where the grid does.
    let probe_area = |inline, rows: Option<f32>| {
        if owner_flow.is_horizontal() {
            CssSize {
                width: inline,
                height: rows.or(input.containing.height),
            }
        } else {
            CssSize::definite(rows.unwrap_or(input.containing.width), inline)
        }
    };
    // A height that a parent set is space for the items and no reference for percentages. That of
    // the content is neither: it was found without a height.
    let set_height = input
        .available_height_if_indefinite
        .filter(|(_, origin)| owner_flow.is_horizontal() && *origin == SizeOrigin::Set);
    let containing_inline_size = input.basis.inline().unwrap_or(0.0);
    let parent_subgrid = input.subgrid;
    let probe_env = LayoutEnv::from_input(input, dispatch);
    for item in items.iter_mut() {
        let spanned = &rows[item.row_start..item.row_start + item.row_span];
        let rows_size = (spanned.iter().copied().sum::<Option<f32>>())
            .map(|size| size + elidex_layout_block::total_gap(item.row_span, row_gap));
        let probe_area = |inline| probe_area(inline, rows_size);
        let child_style = elidex_layout_block::get_style(dom, item.entity);
        let padding = elidex_layout_block::resolve_padding(&child_style, containing_inline_size);
        let border = sanitize_border(&child_style);
        item.pb = EdgeSizes::new(
            padding.top + border.top,
            padding.right + border.right,
            padding.bottom + border.bottom,
            padding.left + border.left,
        );
        item.margin = EdgeSizes::new(
            resolve_margin(&child_style.margin_top, containing_inline_size),
            resolve_margin(&child_style.margin_right, containing_inline_size),
            resolve_margin(&child_style.margin_bottom, containing_inline_size),
            resolve_margin(&child_style.margin_left, containing_inline_size),
        );

        // For subgrid items, pass parent's subgrid context through so nested
        // subgrids receive parent track sizes during intrinsic probes.
        let probe_subgrid = if item.is_subgrid_cols || item.is_subgrid_rows {
            parent_subgrid
        } else {
            None
        };
        // The item's own inline axis keeps its stated size and limits
        // (#11-intrinsic-contribution-producer).
        let mut subgridded = item.subgridded(owner_flow.is_horizontal());
        if child_style.writing_mode.is_horizontal() {
            subgridded.width = false;
        } else {
            subgridded.height = false;
        }
        let assigned = UsedAssignment {
            subgridded,
            ..Default::default()
        };

        // Min-content probe: layout at near-zero width (CSS Grid §12.3).
        // Save descendant styles first — layout probes can mutate styles
        // (e.g. flex's place_items overwrites child widths).
        let saved_styles = elidex_layout_block::save_descendant_styles(dom, item.entity);
        let min_input = LayoutInput {
            item_context: elidex_layout_block::ItemContext::Independent,
            assigned,
            available_height_if_indefinite: set_height,
            containing: probe_area(1.),
            subgrid: probe_subgrid,
            ..LayoutInput::probe(
                &probe_env,
                elidex_layout_block::PercentageBasis::from_size(probe_area(1.), owner_flow),
                1.0,
            )
        };
        let min_lb = dispatch.layout(dom, item.entity, &min_input).layout_box;
        item.min_content_size = Size::new(
            min_lb.content.size.width + item.pb.horizontal(),
            min_lb.content.size.height + item.pb.vertical(),
        );
        // Restore styles corrupted by the min-content probe.
        elidex_layout_block::restore_descendant_styles(dom, &saved_styles);

        // Max-content probe: layout at container width.
        let max_input = LayoutInput {
            item_context: elidex_layout_block::ItemContext::Independent,
            assigned,
            available_height_if_indefinite: set_height,
            containing: probe_area(container_inline),
            subgrid: probe_subgrid,
            ..LayoutInput::probe(
                &probe_env,
                elidex_layout_block::PercentageBasis::from_size(
                    probe_area(container_inline),
                    owner_flow,
                ),
                container_inline,
            )
        };
        let max_lb = dispatch.layout(dom, item.entity, &max_input).layout_box;
        item.content_size = Size::new(
            max_lb.content.size.width + item.pb.horizontal(),
            max_lb.content.size.height + item.pb.vertical(),
        );
    }
}

/// Keep the two existing column probes independent of row sizing.
pub(crate) fn column_contributions(
    items: &[GridItem],
    horizontal: bool,
) -> Vec<track::TrackContribution> {
    items
        .iter()
        .map(|item| {
            let (min, max, margin) = if horizontal {
                (
                    item.min_content_size.width,
                    item.content_size.width,
                    item.margin.horizontal(),
                )
            } else {
                (
                    item.min_content_size.height,
                    item.content_size.height,
                    item.margin.vertical(),
                )
            };
            track::TrackContribution {
                start: item.col_start,
                span: item.col_span,
                min_content: min + margin,
                max_content: max + margin,
                minimum: None,
            }
        })
        .collect()
}

/// CSS Grid 2 §§12.1, 11.5: after column sizing the entire span, including
/// distributed space between its tracks, is available for row measurement.
pub(super) fn row_contributions(
    dom: &mut EcsDom,
    items: &mut [GridItem],
    owner_flow: WritingModeContext,
    env: &LayoutEnv<'_>,
    parent: Option<&elidex_layout_block::SubgridContext>,
    columns: &[track::ResolvedTrack],
    positions: &[f32],
) -> Vec<track::TrackContribution> {
    let horizontal = owner_flow.is_horizontal();
    items
        .iter_mut()
        .map(|item| {
            let inline =
                crate::position::cell_span_size(columns, positions, item.col_start, item.col_span);
            let (mut input, _) = crate::position::area_input(
                dom,
                item,
                env,
                owner_flow,
                elidex_plugin::Point::ZERO,
                inline,
                None,
            );
            if item.is_subgrid_cols || item.is_subgrid_rows {
                input.subgrid = parent;
            }
            let lb = env.dispatch.layout(dom, item.entity, &input).layout_box;
            let outer = lb.margin_box().size;
            let extent = if horizontal {
                outer.height
            } else {
                outer.width
            };
            item.row_measurement = Some((inline, lb));
            track::TrackContribution {
                start: item.row_start,
                span: item.row_span,
                min_content: extent,
                max_content: extent,
                minimum: None,
            }
        })
        .collect()
}

/// Set the minimum contributions (CSS Grid 2 §12.5 step 2) to the measured rows: where they do
/// not depend on whether `min-height` is 0 or `auto`, and for the other items in one flexible
/// row with `from_rows`, using their computed minimum. The rest stay `None`
/// (#11-grid-track-ignores-minimum-contribution).
///
/// `from_rows`: the rows, or a parent, gave the grid its size, and no percentage resolves
/// against it.
pub(crate) fn set_row_minimums(
    dom: &EcsDom,
    items: &[GridItem],
    contributions: &mut [track::TrackContribution],
    definitions: &[TrackSize],
    from_rows: bool,
    horizontal: bool,
) {
    for (item, contribution) in items.iter().zip(contributions) {
        let Some((_, lb)) = &item.row_measurement else {
            continue;
        };
        let style = elidex_layout_block::get_style(dom, item.entity);
        let extent = contribution.min_content;
        let across_flexible = definitions
            .iter()
            .skip(item.row_start)
            .take(item.row_span)
            .any(track::is_flexible_definition);
        let scrolls = style.overflow_x.allows_programmatic_scroll()
            || style.overflow_y.allows_programmatic_scroll();
        // §6.6: the automatic minimum size is 0 for a scroll container, and for an item that
        // spans several tracks of which one is flexible.
        let no_automatic_minimum = if item.row_span == 1 {
            let minimum = if horizontal {
                &style.min_height
            } else {
                &style.min_width
            };
            scrolls || (across_flexible && from_rows && !minimum.is_auto())
        } else {
            across_flexible
        };
        contribution.minimum = if no_automatic_minimum {
            Some(minimum_contribution_without_automatic_minimum(
                &style, item, lb, horizontal, extent,
            ))
        } else {
            (item.row_span == 1 && across_flexible && from_rows).then_some(extent)
        };
    }
}

/// The minimum contribution to the rows of an item whose automatic minimum size is 0: the
/// measured `extent` where the preferred size is a length, and otherwise the outer size at the
/// minimum size.
fn minimum_contribution_without_automatic_minimum(
    style: &ComputedStyle,
    item: &GridItem,
    lb: &LayoutBox,
    horizontal: bool,
    extent: f32,
) -> f32 {
    let assigned = UsedAssignment {
        subgridded: item.subgridded(horizontal),
        ..Default::default()
    };
    let sizing = AxisSizing::for_box(style, assigned, !horizontal);
    let (content, edges) = if horizontal {
        (
            lb.content.size.height,
            lb.padding.vertical() + lb.border.vertical(),
        )
    } else {
        (
            lb.content.size.width,
            lb.padding.horizontal() + lb.border.horizontal(),
        )
    };
    if sizing.specified(None, edges).is_some() {
        extent
    } else {
        // CSS Sizing 3 §5.2.1 rule 4: resolve a cyclic percentage
        // against zero, preserving the length term of a mixed minimum.
        extent - content + sizing.limits(Some(0.0), edges).0
    }
}

// ---------------------------------------------------------------------------
// Track definitions
// ---------------------------------------------------------------------------

/// Convert percentage tracks to auto (CSS Grid §7.2.1).
///
/// When the available size on an axis is indefinite, percentage-sized tracks
/// are treated as auto so that intrinsic content sizing takes over. Their maximum is written
/// `max-content`, which §12.5 treats like `auto`: such a track is not stretched (§12.8).
/// A percentage inside `minmax()` is a fixed 0 and not yet `auto`
/// (#11-grid-track-ignores-minimum-contribution). Only the maximum beside an `auto` minimum is
/// written `max-content` too: as a fixed 0 it would limit the contributions of items to 0.
pub(crate) fn percentage_tracks_to_auto(defs: Vec<TrackSize>) -> Vec<TrackSize> {
    let auto = || {
        TrackSize::MinMax(
            Box::new(TrackBreadth::Auto),
            Box::new(TrackBreadth::MaxContent),
        )
    };
    let fixed = |breadth: Box<TrackBreadth>| match *breadth {
        TrackBreadth::Percentage(_) | TrackBreadth::Calc(_) => Box::new(TrackBreadth::Length(0.0)),
        _ => breadth,
    };
    defs.into_iter()
        .map(|def| match def {
            TrackSize::Percentage(_) | TrackSize::Calc(_) => auto(),
            TrackSize::FitContent(cap) if cap.used_value(None).is_none() => auto(),
            TrackSize::MinMax(min, max)
                if *min == TrackBreadth::Auto
                    && matches!(*max, TrackBreadth::Percentage(_) | TrackBreadth::Calc(_)) =>
            {
                auto()
            }
            TrackSize::MinMax(min, max) => TrackSize::MinMax(fixed(min), fixed(max)),
            other => other,
        })
        .collect()
}

/// The size of a track by its maximum, if that is definite (CSS Grid 2 §12.1, §12.4).
pub(crate) fn fixed_maximum(track: &TrackSize, available: f32) -> Option<f32> {
    let TrackSize::MinMax(min, max) = track else {
        return track.fixed_size(available);
    };
    let min = min.fixed_size(available).unwrap_or(0.0);
    max.fixed_size(available).map(|max| max.max(min))
}

/// Build the full list of track definitions (explicit + implicit).
///
/// Implicit tracks cycle through `auto_tracks` per CSS Grid §7.2.4.
pub(crate) fn build_track_definitions(
    explicit: &[TrackSize],
    auto_tracks: &[TrackSize],
    actual_count: usize,
) -> Vec<TrackSize> {
    (0..actual_count)
        .map(|i| {
            explicit.get(i).cloned().unwrap_or_else(|| {
                if auto_tracks.is_empty() {
                    TrackSize::Auto
                } else {
                    let implicit_idx = i.saturating_sub(explicit.len());
                    auto_tracks[implicit_idx % auto_tracks.len()].clone()
                }
            })
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)]
/// Distribute tracks along the container axis (CSS Grid §10.5 / §10.6).
///
/// Adjusts track positions based on `justify-content` / `align-content`.
pub(crate) fn distribute_tracks(
    positions: &mut [f32],
    tracks: &[track::ResolvedTrack],
    gap: f32,
    container_size: f32,
    distribution: ContentAlignment,
    safety: AlignmentSafety,
) {
    if positions.is_empty() || tracks.is_empty() {
        return;
    }
    let used_space = track::total_track_size(tracks, gap);
    let free_space = container_size - used_space;

    let dist = distribution.resolve(false, safety, free_space);
    match dist {
        ContentDistribution::Start | ContentDistribution::Stretch => {
            // No adjustment needed. Stretch is handled in track sizing phase.
        }
        ContentDistribution::End => {
            let offset = free_space;
            for pos in positions.iter_mut() {
                *pos += offset;
            }
        }
        ContentDistribution::Center => {
            let offset = free_space / 2.0;
            for pos in positions.iter_mut() {
                *pos += offset;
            }
        }
        ContentDistribution::SpaceBetween => {
            if tracks.len() <= 1 || free_space <= 0.0 {
                return;
            }
            let extra_gap = free_space / (tracks.len() - 1) as f32;
            for (i, pos) in positions.iter_mut().enumerate() {
                *pos += extra_gap * i as f32;
            }
        }
        ContentDistribution::SpaceAround => {
            if free_space <= 0.0 || tracks.is_empty() {
                return;
            }
            let per_track = free_space / tracks.len() as f32;
            let half = per_track / 2.0;
            for (i, pos) in positions.iter_mut().enumerate() {
                *pos += half + per_track * i as f32;
            }
        }
        ContentDistribution::SpaceEvenly => {
            if free_space <= 0.0 || tracks.is_empty() {
                return;
            }
            let slot = free_space / (tracks.len() + 1) as f32;
            for (i, pos) in positions.iter_mut().enumerate() {
                *pos += slot * (i + 1) as f32;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Grid abs-pos containing block (CSS Grid 2 §10.1)
// ---------------------------------------------------------------------------

/// Resolve the containing block for an absolutely positioned grid child.
///
/// CSS Grid 2 §10.1: If the child specifies grid lines, the grid area is the CB.
/// If all placement is auto, the container padding-box is used.
/// If one axis is auto and the other is placed, the auto axis uses the
/// full extent of the container padding-box.
pub(crate) fn resolve_grid_abspos_cb(
    dom: &EcsDom,
    child: Entity,
    col: &GridAxisInfo<'_>,
    row: &GridAxisInfo<'_>,
    grid: &crate::position::GridPlacement<'_>,
    content: Rect,
    padding: EdgeSizes,
) -> Rect {
    let Some(style) = elidex_layout_block::try_get_style(dom, child) else {
        return content.expand(padding);
    };

    let columns = col.edges(
        &style.grid_column_start,
        &style.grid_column_end,
        grid.col_tracks,
        grid.col_positions,
    );
    let rows = row.edges(
        &style.grid_row_start,
        &style.grid_row_end,
        grid.row_tracks,
        grid.row_positions,
    );
    grid.abspos_area(columns, rows, content, padding)
}

impl GridAxisInfo<'_> {
    /// CSS Grid 2 §10.1: an absent line is auto. A span needs a real
    /// anchor and must not create tracks outside the existing grid.
    fn edges(
        &self,
        start: &GridLine,
        end: &GridLine,
        tracks: &[track::ResolvedTrack],
        positions: &[f32],
    ) -> (Option<f32>, Option<f32>) {
        let count = tracks.len();
        let line = |value: &GridLine, is_end| {
            let index = match value {
                GridLine::Line(n) if *n < 0 => {
                    (self.explicit_count + 1).checked_sub(n.unsigned_abs() as usize)
                }
                GridLine::Line(n) => usize::try_from(*n).ok()?.checked_sub(1),
                _ => placement::resolve_line(value, self.explicit_count, self.name_map, is_end),
            };
            index.filter(|&i| i <= count)
        };
        let mut first = line(start, false);
        let mut last = line(end, true);
        match (first, last) {
            // CSS Grid 2 §8.3.1: swap reversed lines and drop an equal end.
            (Some(a), Some(b)) if a > b => std::mem::swap(&mut first, &mut last),
            (Some(a), Some(b)) if a == b => last = None,
            (Some(a), None) => {
                let span = match end {
                    GridLine::Span(n) => Some(*n as usize),
                    GridLine::SpanNamed(name, n) => {
                        placement::resolve_span_named_forward(name, *n, a, self.name_map)
                    }
                    _ => None,
                };
                last = span.and_then(|n| a.checked_add(n)).filter(|&i| i <= count);
            }
            (None, Some(b)) => {
                let span = match start {
                    GridLine::Span(n) => Some(*n as usize),
                    GridLine::SpanNamed(name, n) => {
                        placement::resolve_span_named_backward(name, *n, b, self.name_map)
                    }
                    _ => None,
                };
                first = span.and_then(|n| b.checked_sub(n));
            }
            _ => {}
        }
        // CSS Grid 2 §11.1: opposite sides of a gutter use different
        // coordinates. The two outermost lines have no gutter.
        let edge = |i: usize, is_end: bool| {
            if i == 0 || (!is_end && i < count) {
                positions.get(i).copied().unwrap_or(0.)
            } else {
                positions[i - 1] + tracks[i - 1].size
            }
        };
        (first.map(|i| edge(i, false)), last.map(|i| edge(i, true)))
    }
}

// Both axes use the same alignment vocabulary after resolving auto.
fn effective_justify(own: JustifySelf, parent: JustifyItems) -> AlignItems {
    match own {
        JustifySelf::Auto => match parent {
            JustifyItems::Normal => AlignItems::Normal,
            JustifyItems::Start => AlignItems::Start,
            JustifyItems::End => AlignItems::End,
            JustifyItems::Center => AlignItems::Center,
            JustifyItems::Stretch => AlignItems::Stretch,
            JustifyItems::Baseline => AlignItems::Baseline,
            JustifyItems::LastBaseline => AlignItems::LastBaseline,
            JustifyItems::FlexStart => AlignItems::FlexStart,
            JustifyItems::FlexEnd => AlignItems::FlexEnd,
            JustifyItems::FlowStart => AlignItems::FlowStart,
            JustifyItems::FlowEnd => AlignItems::FlowEnd,
            JustifyItems::SelfStart => AlignItems::SelfStart,
            JustifyItems::SelfEnd => AlignItems::SelfEnd,
        },
        JustifySelf::Normal => AlignItems::Normal,
        JustifySelf::Start => AlignItems::Start,
        JustifySelf::End => AlignItems::End,
        JustifySelf::Center => AlignItems::Center,
        JustifySelf::Stretch => AlignItems::Stretch,
        JustifySelf::Baseline => AlignItems::Baseline,
        JustifySelf::LastBaseline => AlignItems::LastBaseline,
        JustifySelf::FlexStart => AlignItems::FlexStart,
        JustifySelf::FlexEnd => AlignItems::FlexEnd,
        JustifySelf::FlowStart => AlignItems::FlowStart,
        JustifySelf::FlowEnd => AlignItems::FlowEnd,
        JustifySelf::SelfStart => AlignItems::SelfStart,
        JustifySelf::SelfEnd => AlignItems::SelfEnd,
    }
}

/// CSS Grid 2 §§9, 11.2. Subgridded axes ignore alignment. An auto margin
/// takes positive free space in sizing and excludes first-baseline sharing.
fn grid_alignment(
    value: AlignItems,
    subgrid: bool,
    auto_margin: bool,
    safety: Option<AlignmentSafety>,
) -> (AlignItems, Option<AlignmentSafety>) {
    if subgrid {
        return (AlignItems::Stretch, None);
    }
    match value {
        AlignItems::FlexStart | AlignItems::FlowStart => (AlignItems::Start, safety),
        AlignItems::FlexEnd | AlignItems::FlowEnd => (AlignItems::End, safety),
        AlignItems::Baseline if auto_margin => (AlignItems::SelfStart, Some(AlignmentSafety::Safe)),
        _ => (value, safety),
    }
}

// ---------------------------------------------------------------------------
// Grid intrinsic sizing (placement-based)
// ---------------------------------------------------------------------------

/// What decides the number of repetitions on one physical axis of a grid (CSS Grid 2 §7.2.3.2).
/// `assigned` is a definite size from the parent, `reference` that of percentages on the axis, and
/// `pb` its padding and border. The limits count also where the parent applies them
/// (`limits_by_parent`): they do not size the box there, but the number of tracks is its own.
pub(crate) fn auto_repeat_space(
    style: &ComputedStyle,
    width: bool,
    assigned: Option<f32>,
    reference: Option<f32>,
    pb: f32,
) -> TrackRepeat {
    let sizing = AxisSizing::new(style, width);
    let (min, max) = sizing.limits(reference, pb);
    if let Some(size) = assigned.or_else(|| sizing.definite_content_size(reference, pb)) {
        TrackRepeat::Fits(size)
    } else if max.is_finite() {
        TrackRepeat::FitsMaximum(max.max(min)) // CSS 2 §10.4, §10.7: the minimum wins.
    } else if min > 0.0 {
        TrackRepeat::Fulfils(min)
    } else {
        TrackRepeat::Once
    }
}

/// Compute intrinsic sizes for a grid container using actual placement.
///
/// Runs the full placement pipeline (item collection → expand tracks → place →
/// measure → track sizing) and returns per-column min/max content sizes.
pub fn compute_grid_intrinsic(
    dom: &mut EcsDom,
    question: &elidex_layout_block::intrinsic::ContentQuestion<'_>,
    env: &LayoutEnv<'_>,
) -> elidex_layout_block::IntrinsicSizes {
    let style = question.style();

    // A percentage is cyclic on the inline axis, and zero in the padding (CSS Sizing 3 §5.2.1).
    let wm = WritingModeContext::new(style.writing_mode, style.direction);
    let (padding, border) = (sanitize_padding(style), sanitize_border(style));
    let (horizontal, Size { width, height }) = (wm.is_horizontal(), question.reference());
    let block_reference = if horizontal { height } else { width };
    let repeat = |width, reference, pb| auto_repeat_space(style, width, None, reference, pb);
    let col_repeat = repeat(horizontal, None, inline_pb(&wm, &padding, &border));
    let block_edges = block_pb(&wm, &padding, &border);
    let row_repeat = repeat(!horizontal, block_reference, block_edges);
    let gap = resolve_gap(&style.column_gap, None, 0.0);
    let (cols, rows) = (&style.grid_template_columns, &style.grid_template_rows);
    let col_section = cols.expand_with_names(col_repeat, gap);
    // A percentage row gap resolves where the style makes the block size definite, as in the layout.
    let block_size =
        AxisSizing::new(style, !horizontal).definite_content_size(block_reference, block_edges);
    let row_section =
        rows.expand_with_names(row_repeat, resolve_gap(&style.row_gap, block_size, 0.0));
    // #11-intrinsic-contribution-producer: area-defined tracks are missing from the intrinsic count.
    let explicit_cols = col_section.tracks.len();
    let explicit_rows = row_section.tracks.len();

    // Build line name maps
    let col_name_map =
        placement::build_line_name_map(&col_section.line_names, &style.grid_template_areas, true);
    let row_name_map =
        placement::build_line_name_map(&row_section.line_names, &style.grid_template_areas, false);

    // Collect and place items
    let mut items = collect_grid_items(dom, question.children(), style);
    // CSS Grid 2 §5.2: empty explicit tracks still contribute to intrinsic size.
    items.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then(a.source_order.cmp(&b.source_order))
    });

    let column_flow = matches!(
        style.grid_auto_flow,
        GridAutoFlow::Column | GridAutoFlow::ColumnDense
    );
    let dense = matches!(
        style.grid_auto_flow,
        GridAutoFlow::RowDense | GridAutoFlow::ColumnDense
    );
    placement::place_items(
        &mut items,
        explicit_cols,
        explicit_rows,
        column_flow,
        dense,
        &col_name_map,
        &row_name_map,
    );

    // Intrinsic track contributions use the child's content and outer edges
    // even when the grid has no definite available size (Grid 2 §12.3).
    let deeper = env.deeper();
    let owner_flow = env
        .scroll_limits
        .flow_for_children(dom, question.entity(), style);
    let col_contribs: Vec<_> = items
        .iter()
        .map(|item| {
            // No percentage reference: a grid item's is its grid area, which the column
            // measure has not sized (PR 4 hands it, plan §7.1(b)).
            let (width, height) = (None, None);
            let sizes = elidex_layout_block::intrinsic::intrinsic_contribution(
                dom,
                item.entity,
                owner_flow,
                Size { width, height },
                &deeper,
            );
            track::TrackContribution {
                start: item.col_start,
                span: item.col_span,
                min_content: sizes.min_content,
                max_content: sizes.max_content,
                minimum: None,
            }
        })
        .collect();

    // Determine actual column count
    let actual_cols = items
        .iter()
        .map(|item| item.col_start + item.col_span)
        .max()
        .unwrap_or(explicit_cols)
        .max(explicit_cols);

    // Resolve column tracks using the track sizing algorithm.
    // CSS Grid §7.2.1: in intrinsic sizing (available = 0), percentage tracks
    // are treated as auto so they participate via content contributions.
    let col_defs =
        build_track_definitions(&col_section.tracks, &style.grid_auto_columns, actual_cols);
    let col_defs = percentage_tracks_to_auto(col_defs);
    let collapsed =
        crate::collapsed_auto_fit_tracks(cols, col_repeat, gap, &items, true, actual_cols);
    let columns = |available| {
        track::resolve_tracks(&track::TrackInput {
            definitions: &col_defs,
            contributions: &col_contribs,
            collapsed: &collapsed,
            available,
            gap,
            equal_shares: false,
            stretch: false,
        })
    };
    // Without space each column keeps its base size.
    let mut smallest = columns(Some(0.0));
    for track in &mut smallest {
        track.size = track.base;
    }
    let min_content = track::total_track_size(&smallest, gap);
    elidex_layout_block::IntrinsicSizes {
        min_content,
        // An indefinite space sizes the flexible tracks by their items (§12.7).
        max_content: track::total_track_size(&columns(None), gap).max(min_content),
    }
}

/// Extract inherited parent track sizes for a subgridded axis, if applicable.
///
/// Returns `Some(tracks)` when `track_list` is `Subgrid` and the parent
/// provided sizes for this axis; `None` otherwise.
pub(super) fn inherited_parent_tracks(
    track_list: &elidex_plugin::GridTrackList,
    subgrid: Option<&elidex_layout_block::SubgridContext>,
    is_col: bool,
) -> Option<Vec<track::ResolvedTrack>> {
    if !track_list.is_subgrid() {
        return None;
    }
    let sg = subgrid?;
    let sizes = if is_col {
        sg.col_sizes.as_ref()?
    } else {
        sg.row_sizes.as_ref()?
    };
    Some(
        sizes
            .iter()
            .map(|&size| track::ResolvedTrack::from_fixed_size(size))
            .collect(),
    )
}
