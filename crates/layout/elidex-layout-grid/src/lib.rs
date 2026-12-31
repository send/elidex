//! CSS Grid layout algorithm (CSS Grid Level 1 + Level 2 subgrid).
//!
//! Implements the core grid algorithm: track sizing, item placement,
//! and cell positioning. Supports named grid lines, `grid-template-areas`,
//! grid shorthand properties, and subgrid (CSS Grid Level 2 §2).
//!
// Current simplifications:
// - `inline-grid` treated as block-level

mod expand;
mod fragment;
mod helpers;
mod occupancy;
mod placement;
pub(crate) mod position;
mod track;

/// Threshold for correcting layout sizes after final child layout.
///
/// If the difference between the grid-resolved height and the layout-computed
/// height exceeds this value, the `LayoutBox` is overwritten with the grid size. Sizes that
/// differ by less also count as equal between passes.
const LAYOUT_SIZE_EPSILON: f32 = 0.5;

#[cfg(test)]
mod tests;

pub use helpers::compute_grid_intrinsic;

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::{inline_geometry, AxisSizing, InlineGeometry},
    block_pb, inline_pb, BreakTokenData, EmptyContainerParams, FitTarget, FormattingDispatch,
    LayoutInput, SubgridContext,
};
use elidex_plugin::{
    AlignContent, AlignItems, EdgeSizes, GridAutoFlow, GridLine, GridTrackList, JustifyContent,
    LayoutBox, Point, Rect, Size, TrackSize, WritingModeContext,
};

use helpers::{
    build_track_definitions, collect_grid_items, column_contributions, distribute_tracks,
    fixed_maximum, measure_item_content, percentage_tracks_to_auto, resolve_grid_abspos_cb,
    row_contributions, set_row_minimums,
};

// ---------------------------------------------------------------------------
// GridItem
// ---------------------------------------------------------------------------

/// A grid item with resolved placement and sizing metrics.
#[allow(clippy::struct_excessive_bools)]
struct GridItem<'a> {
    text: Option<Box<elidex_layout_block::items::TextItem<'a>>>,
    entity: Entity,
    source_order: usize,
    order: i32,
    /// 0-based row start index in the grid.
    row_start: usize,
    /// 0-based column start index.
    col_start: usize,
    /// Number of rows this item spans.
    row_span: usize,
    /// Number of columns this item spans.
    col_span: usize,
    /// Original grid-line values (for placement resolution).
    grid_row_start: GridLine,
    grid_row_end: GridLine,
    grid_column_start: GridLine,
    grid_column_end: GridLine,
    /// Column span and measured box for alignment within this sizing pass.
    row_measurement: Option<(f32, LayoutBox)>,
    /// Resolved margins.
    margin: EdgeSizes,
    /// Padding + border on each side.
    pb: EdgeSizes,
    /// Align-self for this item.
    align: AlignItems,
    inline_safety: Option<elidex_plugin::AlignmentSafety>,
    block_safety: Option<elidex_plugin::AlignmentSafety>,
    /// Justify-self for this item.
    justify: AlignItems,
    /// Resolves self-start/end on either physical axis, including orthogonal items.
    self_flow: WritingModeContext,
    has_auto_margin: bool,
    /// Max-content size from initial layout (at container width).
    content_size: Size,
    /// Min-content size from narrow-probe layout.
    min_content_size: Size,
    /// Whether this item is a subgrid on the column axis (CSS Grid Level 2 §2).
    is_subgrid_cols: bool,
    /// Whether this item is a subgrid on the row axis (CSS Grid Level 2 §2).
    is_subgrid_rows: bool,
}

impl GridItem<'_> {
    fn style(&self, dom: &EcsDom) -> elidex_plugin::ComputedStyle {
        self.text.as_ref().map_or_else(
            || elidex_layout_block::get_style(dom, self.entity),
            |run| run.style(),
        )
    }

    /// The physical axes on which the item is a subgrid, in a grid whose inline axis is
    /// `horizontal` or not.
    fn subgridded(&self, horizontal: bool) -> Size<bool> {
        let (width, height) = if horizontal {
            (self.is_subgrid_cols, self.is_subgrid_rows)
        } else {
            (self.is_subgrid_rows, self.is_subgrid_cols)
        };
        Size { width, height }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

use helpers::{auto_repeat_space, inherited_parent_tracks};

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Layout a grid container and return its `LayoutBox`.
#[allow(clippy::too_many_lines)]
// Sequential algorithm phases sharing extensive local state; splitting would add indirection without improving clarity.
pub fn layout_grid(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    dispatch: FormattingDispatch,
) -> elidex_layout_block::LayoutOutcome {
    let offset_x = input.offset.x;
    let offset_y = input.offset.y;
    let depth = input.depth;
    let style = elidex_layout_block::get_style(dom, entity);
    let input = &input.resolve_item(&style);

    // --- 1. Container box model resolution ---
    // Percentage margins/padding resolve against the containing block's inline size
    // (CSS Box Model §4/§5), not the physical width.
    let containing_inline = input.basis.inline().unwrap_or(0.0);
    let padding = elidex_layout_block::resolve_padding(&style, containing_inline);
    let border = elidex_layout_block::sanitize_border(&style);

    // CSS Grid §7.1: column tracks = inline axis, row tracks = block axis.
    // In vertical writing modes, the inline axis is physical Y (height) and
    // block axis is physical X (width).
    let wm = WritingModeContext::new(style.writing_mode, style.direction);
    let is_horizontal_wm = wm.is_horizontal();
    let InlineGeometry {
        size: container_inline_size,
        margin,
        ..
    } = inline_geometry(&style, input, inline_pb(&wm, &padding, &border), None);
    let content_x = offset_x + margin.left + border.left + padding.left;
    let content_y = offset_y + margin.top + border.top + padding.top;
    let content_origin = Point::new(content_x, content_y);

    let assigned_block = input.assigned.axis(!is_horizontal_wm);
    let block_sizing = AxisSizing::for_box(&style, input.assigned, !is_horizontal_wm);
    let block_edges = block_pb(&wm, &padding, &border);
    let block_reference = if is_horizontal_wm {
        input.basis.size.height
    } else {
        input.basis.size.width
    };
    let block_available = assigned_block
        .reference_or_else(|| block_sizing.definite_content_size(block_reference, block_edges));

    let used_block = assigned_block.used.or(block_available);
    // The grid's own limits, for a size that comes from its rows.
    let limited = |size| block_sizing.constrained(size, block_reference, block_edges);
    let mut gap_col =
        elidex_layout_block::resolve_gap(&style.column_gap, Some(container_inline_size), 0.0);
    // CSS Grid 2 §9: use the parent gutter. Explicit adjustments are tracked
    // in #11-subgrid-explicit-gap-adjustment.
    let parent_row_gap = input
        .subgrid
        .filter(|_| style.grid_template_rows.is_subgrid())
        .and_then(|sg| sg.row_gap);
    // CSS Gaps 1 §2.3: a percentage is zero while the size is indefinite.
    let row_gap_in = |size: Option<f32>| {
        parent_row_gap
            .unwrap_or_else(|| elidex_layout_block::resolve_gap(&style.row_gap, size, 0.0))
    };
    let unsized_gap_row = row_gap_in(block_available);

    // Explicit tracks can size a grid even when it has no children.
    let children = elidex_layout_block::items::layout_children(dom, entity, input.placement());
    if elidex_layout_block::limit::reached(depth) {
        let block_size = used_block.unwrap_or_else(|| limited(0.0));
        let (content_width, content_height) = if is_horizontal_wm {
            (container_inline_size, block_size)
        } else {
            (block_size, container_inline_size)
        };
        return elidex_layout_block::empty_container_box(
            dom,
            entity,
            &EmptyContainerParams {
                content_origin,
                content_width,
                resolved_height: Some(content_height),
                padding,
                border,
                margin,
                layout_generation: input.layout_generation,
            },
            input.placement(),
        )
        .into();
    }

    // --- 2. Collect child items (skip display:none) ---
    let grid_env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
    let mut items = collect_grid_items(dom, entity, &children, &style, &grid_env);

    // --- 3. Sort by order (stable) ---
    items.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then(a.source_order.cmp(&b.source_order))
    });

    // --- 4. Expand auto-repeat and determine explicit grid size ---
    let col_track_list = &style.grid_template_columns;
    let row_track_list = &style.grid_template_rows;

    if col_track_list.is_subgrid() {
        if let Some(pg) = input.subgrid.and_then(|sg| sg.col_gap) {
            gap_col = pg;
        }
    }

    // A shrink-to-fit width, or a height that is no reference for percentages, comes from the
    // content: the style decides there. A percentage limit was cyclic in that measure and has
    // been applied to the width since, so with one the width decides.
    let shrunk = matches!(input.assigned.fit, FitTarget::ShrinkToFit(_))
        && !AxisSizing::new(&style, is_horizontal_wm).has_percentage_limit();
    let inline = (!shrunk).then_some(container_inline_size);
    let block = assigned_block.reference_or_else(|| None);
    let repeat = |width, size, reference, pb| auto_repeat_space(&style, width, size, reference, pb);
    let inline_edges = inline_pb(&wm, &padding, &border);
    let col_repeat = repeat(is_horizontal_wm, inline, None, inline_edges);
    let row_repeat = repeat(!is_horizontal_wm, block, block_reference, block_edges);
    let col_section = col_track_list.expand_with_names(col_repeat, gap_col);
    let row_section = row_track_list.expand_with_names(row_repeat, unsized_gap_row);
    let expanded_cols = &col_section.tracks;
    let expanded_rows = &row_section.tracks;
    // #11-intrinsic-contribution-producer: area-defined tracks are missing from the layout count.
    let explicit_cols = expanded_cols.len();
    let explicit_rows = expanded_rows.len();

    // --- 4b. Build line name maps ---
    let col_name_map =
        placement::build_line_name_map(&col_section.line_names, &style.grid_template_areas, true);
    let row_name_map =
        placement::build_line_name_map(&row_section.line_names, &style.grid_template_areas, false);

    // --- 5-7. Placement ---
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

    // --- Determine actual grid dimensions (may exceed explicit) ---
    let actual_cols = items
        .iter()
        .map(|item| item.col_start.saturating_add(item.col_span))
        .max()
        .unwrap_or(explicit_cols)
        .max(explicit_cols);
    let actual_rows = items
        .iter()
        .map(|item| item.row_start.saturating_add(item.row_span))
        .max()
        .unwrap_or(explicit_rows)
        .max(explicit_rows);

    // --- Subgrid: check if parent provided track context ---
    let has_subgrid = items.iter().any(|i| i.is_subgrid_cols || i.is_subgrid_rows);
    let max_passes = if has_subgrid { 3 } else { 1 };
    let mut prev_col_sizes: Vec<f32> = Vec::new();
    let mut prev_row_sizes: Vec<f32> = Vec::new();

    // Subgrid multi-pass convergence loop (CSS Grid Level 2 §2).
    // Phases 8-11 may iterate when subgrid items contribute content sizes
    // that change parent track sizing. Max 3 passes, early exit on convergence.
    let mut col_tracks: Vec<track::ResolvedTrack> = Vec::new();
    let mut row_tracks: Vec<track::ResolvedTrack> = Vec::new();
    let mut col_positions: Vec<f32> = Vec::new();
    let mut row_positions: Vec<f32> = Vec::new();
    let mut gap_row = unsized_gap_row;
    let mut content_block = 0.0;

    let item_flow = input.flow_for_children(dom, entity, &style);
    let row_defs = build_track_definitions(expanded_rows, &style.grid_auto_rows, actual_rows);
    let auto_row_defs = percentage_tracks_to_auto(row_defs.clone());
    // The rows of a subgrid have the sizes of the parent's tracks, not of its own definitions.
    let inherits_rows = inherited_parent_tracks(row_track_list, input.subgrid, false).is_some();
    let sized_defs = block_available.map_or(&auto_row_defs, |_| &row_defs);
    let fixed_rows: Vec<_> = sized_defs
        .iter()
        .map(|row| fixed_maximum(row, block_available.unwrap_or(0.0)).filter(|_| !inherits_rows))
        .collect();
    for pass in 0..max_passes {
        // --- 8. Measure content sizes (initial layout) ---
        // Measure at inline-available width (column = inline axis).
        measure_item_content(
            dom,
            &mut items,
            container_inline_size,
            (&fixed_rows, unsized_gap_row),
            item_flow,
            input,
            dispatch,
        );

        // --- Build per-item intrinsic size contributions ---
        let col_contribs = column_contributions(&items, is_horizontal_wm);

        // --- 9. Resolve column tracks ---
        // If this grid is itself a subgrid on columns, use parent track sizes.
        col_tracks =
            if let Some(parent) = inherited_parent_tracks(col_track_list, input.subgrid, true) {
                parent
            } else {
                let col_defs =
                    build_track_definitions(expanded_cols, &style.grid_auto_columns, actual_cols);
                let collapsed = collapsed_auto_fit_tracks(
                    col_track_list,
                    col_repeat,
                    gap_col,
                    &items,
                    true,
                    actual_cols,
                );
                track::resolve_tracks(&track::TrackInput {
                    definitions: &col_defs,
                    contributions: &col_contribs,
                    collapsed: &collapsed,
                    available: Some(container_inline_size),
                    gap: gap_col,
                    constraint: crate::track::Constraint::Columns,
                    stretch: matches!(
                        style.justify_content,
                        JustifyContent::Normal | JustifyContent::Stretch
                    ),
                })
            };

        col_positions = track::compute_track_positions(&col_tracks, gap_col);
        if !col_track_list.is_subgrid()
            || input.subgrid.and_then(|sg| sg.col_sizes.as_ref()).is_none()
        {
            distribute_tracks(
                &mut col_positions,
                &col_tracks,
                gap_col,
                container_inline_size,
                elidex_layout_block::content_alignment::ContentAlignment::Justify(
                    style.justify_content,
                    Some(style.direction),
                ),
                style.justify_content_safety.unwrap_or_default(),
            );
        }
        let mut row_contribs = row_contributions(
            dom,
            &mut items,
            item_flow,
            &grid_env,
            input.subgrid,
            &col_tracks,
            &col_positions,
        );
        // --- 10. Resolve row tracks ---
        if let Some(parent) = inherited_parent_tracks(row_track_list, input.subgrid, false) {
            row_tracks = parent;
            content_block = used_block
                .unwrap_or_else(|| limited(track::total_track_size(&row_tracks, unsized_gap_row)));
            gap_row = row_gap_in(Some(content_block));
            row_positions = track::compute_track_positions(&row_tracks, gap_row);
        } else {
            let collapsed = collapsed_auto_fit_tracks(
                row_track_list,
                row_repeat,
                unsized_gap_row,
                &items,
                false,
                actual_rows,
            );
            set_row_minimums(
                dom,
                &items,
                &mut row_contribs,
                &row_defs,
                block_available.is_none(),
                is_horizontal_wm,
            );
            let resolve_rows = |definitions: &[TrackSize], available, gap| {
                track::resolve_tracks(&track::TrackInput {
                    definitions,
                    contributions: &row_contribs,
                    collapsed: &collapsed,
                    available,
                    gap,
                    constraint: crate::track::Constraint::Rows,
                    stretch: matches!(
                        style.align_content,
                        AlignContent::Normal | AlignContent::Stretch
                    ),
                })
            };
            // CSS Grid 2 §12 steps 2 and 3: find the size of the grid, then size the rows in it.
            // §7.2.1: a percentage is `auto` for the first, and resolves against that size in
            // the second.
            let unsized_gap = row_gap_in(None);
            let natural = track::total_track_size(
                &resolve_rows(&auto_row_defs, None, unsized_gap),
                unsized_gap,
            );
            content_block = used_block.unwrap_or_else(|| limited(natural));
            gap_row = row_gap_in(Some(content_block));
            row_tracks = resolve_rows(&row_defs, Some(content_block), gap_row);
            row_positions = track::compute_track_positions(&row_tracks, gap_row);
            distribute_tracks(
                &mut row_positions,
                &row_tracks,
                gap_row,
                content_block,
                elidex_layout_block::content_alignment::ContentAlignment::Align(
                    style.align_content,
                ),
                style.align_content_safety.unwrap_or_default(),
            );
        }

        // Convergence check for subgrid multi-pass.
        if has_subgrid && pass < max_passes - 1 {
            let cur_col: Vec<f32> = col_tracks.iter().map(|t| t.size).collect();
            let cur_row: Vec<f32> = row_tracks.iter().map(|t| t.size).collect();
            if pass > 0 {
                let cols_converged = cur_col.len() == prev_col_sizes.len()
                    && cur_col.iter().zip(prev_col_sizes.iter()).all(|(a, b)| {
                        let diff = (a - b).abs();
                        diff.is_finite() && diff < LAYOUT_SIZE_EPSILON
                    });
                let rows_converged = cur_row.len() == prev_row_sizes.len()
                    && cur_row.iter().zip(prev_row_sizes.iter()).all(|(a, b)| {
                        let diff = (a - b).abs();
                        diff.is_finite() && diff < LAYOUT_SIZE_EPSILON
                    });
                if cols_converged && rows_converged {
                    break;
                }
            }
            prev_col_sizes = cur_col;
            prev_row_sizes = cur_row;
        } else {
            break;
        }
    }

    // --- Parse break token for resumption ---
    let (resume_row, resume_child_bts) = match input.break_token {
        Some(bt) => match &bt.mode_data {
            Some(BreakTokenData::Grid {
                row_index,
                child_break_tokens,
            }) => (*row_index, child_break_tokens.clone()),
            _ => (0, Vec::new()),
        },
        None => (0, Vec::new()),
    };
    let _ = &resume_child_bts; // consumed by fragmentainer (multicol/paged media) for clip/offset
    debug_assert!(
        resume_row == 0 || input.break_token.is_some(),
        "resume_row > 0 without break token"
    );

    // --- 12. Position items + final layout ---
    // Build SubgridContext for child subgrids that need parent track info.
    let subgrid_ctx = if has_subgrid {
        Some(SubgridContext {
            col_sizes: Some(col_tracks.iter().map(|t| t.size).collect()),
            row_sizes: Some(row_tracks.iter().map(|t| t.size).collect()),
            col_line_names: col_section.line_names.clone(),
            row_line_names: row_section.line_names.clone(),
            col_gap: Some(gap_col),
            row_gap: Some(gap_row),
        })
    } else {
        None
    };
    let placement = position::GridPlacement {
        col_tracks: &col_tracks,
        row_tracks: &row_tracks,
        col_positions: &col_positions,
        row_positions: &row_positions,
        content_origin,
        container_inline_size,
        block_extent: content_block,
        direction: style.direction,
        subgrid_ctx: subgrid_ctx.as_ref(),
        writing_mode: style.writing_mode,
        item_flow,
    };
    let grid_baseline = position::position_items(dom, &items, &placement, &grid_env);

    // --- 12b. Fragmentation (CSS Grid L1 §10) ---
    let (result_break_token, propagated_break_before, propagated_break_after) =
        if let Some(&frag) = input.fragmentainer {
            fragment::compute_grid_fragmentation(
                dom,
                entity,
                &items,
                &row_tracks,
                gap_row,
                frag,
                resume_row,
            )
        } else {
            (None, None, None)
        };

    // --- 13. Container dimensions ---
    // CSS Grid §7.1: column tracks = inline axis, row tracks = block axis.
    // In horizontal: width = inline, height = block.
    // In vertical: width = block, height = inline.
    let (final_content_width, mut final_content_height) = if is_horizontal_wm {
        (container_inline_size, content_block)
    } else {
        (content_block, container_inline_size)
    };

    // If fragmentation produced a break, clamp content height to consumed size.
    if let Some(ref bt) = result_break_token {
        final_content_height = final_content_height.min(bt.consumed_block_size);
    }

    // --- 14. LayoutBox ---
    // Grid container baseline (CSS Grid 2 §11.6).
    let first_baseline = grid_baseline;

    let lb = LayoutBox {
        content: Rect::from_origin_size(
            content_origin,
            Size::new(final_content_width, final_content_height),
        ),
        padding,
        border,
        margin,
        first_baseline,
        layout_generation: 0,
    };
    dom.put_output(entity, lb.clone(), input.placement());

    // --- 15. Layout positioned descendants ---
    // CSS Grid 2 §10.1: Grid containers establish containing blocks for abs-pos
    // children. When placement properties specify grid lines, the grid area
    // is the CB; otherwise, the container padding-box is used.
    let is_root = dom.get_parent(entity).is_none();
    let is_cb = !input.probe.is_probe()
        && (is_root
            || elidex_layout_block::helpers::BoxTree::owns_positioned_descendants(
                dom, entity, &style,
            ));
    let mut static_positions = elidex_layout_block::positioned::collect_abspos_static_positions(
        dom,
        &children,
        content_origin,
    );
    if is_cb {
        let pb = lb.padding_box();
        let (abs_children, fixed_children) =
            elidex_layout_block::positioned::collect_positioned_descendants(dom, entity);

        let col_axis = helpers::GridAxisInfo {
            name_map: &col_name_map,
            explicit_count: explicit_cols,
        };
        let row_axis = helpers::GridAxisInfo {
            name_map: &row_name_map,
            explicit_count: explicit_rows,
        };
        let pos_env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
        for child in abs_children {
            let cb = resolve_grid_abspos_cb(
                dom, child, &col_axis, &row_axis, &placement, lb.content, lb.padding,
            );
            let sp = static_positions.get(&child).copied().unwrap_or(cb.origin);
            elidex_layout_block::positioned::layout_absolutely_positioned(
                dom,
                child,
                &cb,
                Some((entity, &style)),
                sp,
                &pos_env,
            );
        }

        // Fixed children use viewport CB (or transform CB).
        let has_transform = style.has_transform;
        for child in fixed_children {
            let (cb, sp_default) = if has_transform {
                (pb, pb.origin)
            } else if let Some(vp) = input.viewport {
                (Rect::new(0.0, 0.0, vp.width, vp.height), Point::ZERO)
            } else {
                continue;
            };
            let sp = static_positions.get(&child).copied().unwrap_or(sp_default);
            elidex_layout_block::positioned::layout_absolutely_positioned(
                dom,
                child,
                &cb,
                Some((entity, &style)),
                sp,
                &pos_env,
            );
        }
        static_positions = std::collections::HashMap::new();
    }

    elidex_layout_block::LayoutOutcome {
        layout_box: lb,
        natural_block_size: None,
        static_positions,
        break_token: result_break_token,
        overflows: false,
        extent: None,
        propagated_break_before,
        propagated_break_after,
    }
}

// ---------------------------------------------------------------------------
// Auto-fit collapse
// ---------------------------------------------------------------------------

/// The tracks that `auto-fit` collapses, one flag for each of the `count` tracks of the axis:
/// the repeated tracks that no item is placed into or spans across (CSS Grid 2 §7.2.3.2).
///
/// `space` and `gap` are those that `track_list` was expanded with.
fn collapsed_auto_fit_tracks(
    track_list: &GridTrackList,
    space: elidex_plugin::TrackRepeat,
    gap: f32,
    items: &[GridItem],
    is_column: bool,
    count: usize,
) -> Vec<bool> {
    let mut collapsed = vec![false; count];
    if !track_list.is_auto_fit() {
        return collapsed;
    }
    if let Some(range) = track_list.auto_repeat_range(space, gap) {
        collapsed[range].fill(true);
    }
    for item in items {
        let (start, span) = if is_column {
            (item.col_start, item.col_span)
        } else {
            (item.row_start, item.row_span)
        };
        collapsed[start..start + span].fill(false);
    }
    collapsed
}
