//! CSS Table layout algorithm (CSS 2.1 §17, simplified).
//!
//! Implements the core table layout: row/column sizing, item placement,
//! border-collapse/separate models, colspan/rowspan, and captions.
//!
//! **Dimension limits:** Tables are capped at `MAX_TABLE_COLS` (1,000) columns and
//! `MAX_TABLE_ROWS` (65,534) rows per WHATWG §4.9.11.  The collapsed border
//! resolution grid has a cell-count budget and falls back to separate borders
//! when exceeded.
//!
//! **Invariant:** After `build_cell_grid`, all `CellInfo` satisfy
//! `cell.col < num_cols` and `cell.row < num_rows`.  Parallel vectors
//! `cells`, `cell_styles`, `cell_layout_boxes`, and `collapsed_borders`
//! always have identical length.
//!
//! Current simplifications:
//! - `<col>` span attribute read from HTML (clamped to 1–1000 per WHATWG §4.9.11)
//! - Cells are laid out twice (height probe + final positioning); could cache first pass

mod algo;
mod cell_box;
mod fixup;
mod fragment;
mod grid;
mod helpers;
mod structure;
mod tracks;

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    horizontal_pb, sanitize_border, vertical_pb, BreakTokenData, FormattingDispatch, LayoutInput,
    MAX_LAYOUT_DEPTH,
};
use elidex_plugin::{
    BorderCollapse, CaptionSide, ComputedStyle, CssSize, Direction, Display, EdgeSizes, LayoutBox,
    Point, VerticalAlign, WritingModeContext,
};

use algo::resolve_collapsed_borders;
pub(crate) use algo::CollapsedBorders;
#[cfg(feature = "fixtures")]
pub use fixup::trace;
use fixup::{fixup, Container};
pub use fixup::{wrap_misparented_table_parts, LayoutAfterWalk};
pub(crate) use grid::{
    build_cell_grid, cell_available_width, collect_all_rows, span_end_col, span_end_row, CellInfo,
    RowInfo,
};
use helpers::{
    box_total_height, build_table_layout_box, collect_col_info, compute_column_widths,
    TableColumnInput,
};
pub use structure::{fixup_table, in_left_out_table, TableDispatch};
// Re-exported for tests (col_span.rs uses `crate::col_span_count`).
#[cfg(test)]
pub(crate) use helpers::col_span_count;

/// Content start, used content extent and end decoration along the table block axis.
fn cell_edges(cell: &LayoutBox, wm: WritingModeContext) -> (f32, f32, f32) {
    if wm.is_horizontal() {
        (
            cell.padding.top + cell.border.top,
            cell.content.size.height,
            cell.padding.bottom + cell.border.bottom,
        )
    } else if wm.is_block_reversed() {
        (
            cell.padding.right + cell.border.right,
            cell.content.size.width,
            cell.padding.left + cell.border.left,
        )
    } else {
        (
            cell.padding.left + cell.border.left,
            cell.content.size.width,
            cell.padding.right + cell.border.right,
        )
    }
}

/// A table cell's baseline from the block-start edge of its border box (CSS 2 §17.5.3):
/// that of its first line or, without one, the end of its content box.
fn cell_baseline(cell: &LayoutBox, wm: WritingModeContext) -> f32 {
    let (edges, content, _) = cell_edges(cell, wm);
    edges + cell.first_baseline.unwrap_or(content)
}

// ---------------------------------------------------------------------------
// Anonymous table object generation (CSS 2.1 §17.2.1)
// ---------------------------------------------------------------------------

/// Wrap consecutive non-table-cell children in rows with anonymous table-cell boxes.
///
/// CSS 2.1 §17.2.1 Stage 2 Rule 3: any child of a table-row that is not a
/// table-cell generates an anonymous table-cell wrapper.
fn wrap_non_cell_content_in_rows(dom: &mut EcsDom, all_rows: &[RowInfo]) {
    for row_info in all_rows {
        fixup(dom, row_info.entity, Container::Row);
    }
}

// ---------------------------------------------------------------------------
// Row group info for border collapse
// ---------------------------------------------------------------------------

/// Row-group metadata for border-collapse resolution.
pub(crate) struct RowGroupInfo {
    pub(crate) style: ComputedStyle,
    pub(crate) start_row: usize,
    /// Exclusive end row index.
    pub(crate) end_row: usize,
}

/// Column-group metadata for border-collapse resolution (CSS 2.1 §17.6.2.1).
pub(crate) struct ColGroupBorderInfo {
    pub(crate) style: ComputedStyle,
    pub(crate) start_col: usize,
    /// Exclusive end column index.
    pub(crate) end_col: usize,
}

/// The style and the rows of each row group that has rows.
fn collect_row_group_infos(dom: &EcsDom, all_rows: &[RowInfo]) -> Vec<RowGroupInfo> {
    let mut infos = Vec::new();
    let mut start_row = 0;
    for rows in all_rows.chunk_by(|a, b| a.group == b.group) {
        let end_row = start_row + rows.len();
        if let Some(group) = rows[0].group {
            infos.push(RowGroupInfo {
                style: elidex_layout_block::get_style(dom, group),
                start_row,
                end_row,
            });
        }
        start_row = end_row;
    }
    infos
}

/// Redistribute surplus table height proportionally across rows.
///
/// CSS 2.1 §17.5.3 does not define how extra space is distributed
/// ("CSS 2.1 does not define how extra space is distributed").
/// We use proportional distribution based on content height,
/// which matches Chromium behavior.
#[allow(clippy::cast_precision_loss)] // row count is small
fn redistribute_surplus(row_heights: &mut [f32], surplus: f32) {
    let total: f32 = row_heights.iter().sum();
    if total > f32::EPSILON {
        for h in row_heights.iter_mut() {
            let ratio = *h / total;
            if ratio.is_finite() {
                *h += surplus * ratio;
            }
        }
    } else {
        // All rows are zero height: distribute equally.
        let per_row = surplus / row_heights.len().max(1) as f32;
        for h in row_heights.iter_mut() {
            *h += per_row;
        }
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Layout a `display: table` or `display: inline-table` element.
///
/// # Arguments
///
/// * `dom` — ECS DOM to read styles from and write layout boxes to
/// * `entity` — the table element entity
/// * `input` — contextual layout parameters (containing block size, offsets, `font_db`, depth)
/// * `dispatch` — how to reach the formatters of child elements
#[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
pub fn layout_table(
    dom: &mut EcsDom,
    entity: Entity,
    input: &LayoutInput<'_>,
    dispatch: FormattingDispatch,
) -> elidex_layout_block::LayoutOutcome {
    let containing_height = input.basis.size.height;
    let offset_x = input.offset.x;
    let offset_y = input.offset.y;
    let font_db = input.font_db;
    let depth = input.depth;
    if depth >= MAX_LAYOUT_DEPTH && input.assigned == elidex_layout_block::UsedAssignment::default()
    {
        return LayoutBox::default().into();
    }

    // --- Parse break token for resumption ---
    let (resume_row, bt_thead_entity, bt_tfoot_entity) = match input.break_token {
        Some(bt) => match &bt.mode_data {
            Some(BreakTokenData::Table {
                row_index,
                thead_entity,
                tfoot_entity,
            }) => (*row_index, *thead_entity, *tfoot_entity),
            _ => (0, None, None),
        },
        None => (0, None, None),
    };
    let is_continuation = resume_row > 0;
    debug_assert!(
        resume_row == 0 || input.break_token.is_some(),
        "resume_row > 0 without break token"
    );

    let style = elidex_layout_block::get_style(dom, entity);
    let input = &input.resolve_item(&style);
    let is_rtl = style.direction == Direction::Rtl;
    let wm = WritingModeContext::new(style.writing_mode, style.direction);
    let is_horizontal_wm = wm.is_horizontal();
    // The table's box is the containing block of its captions and of its cells.
    let child_flow = input.flow_for_children(dom, entity, &style);
    let is_collapse = style.border_collapse == BorderCollapse::Collapse;
    // CSS 2.1 §17.6.2: in the collapsing border model, the table has no padding.
    let padding = if is_collapse {
        EdgeSizes::default()
    } else {
        elidex_layout_block::resolve_padding(&style, input.basis.inline().unwrap_or(0.0))
    };
    // CSS 2.1 §17.6.2: in the collapsing border model, the table's own border
    // is not rendered — borders exist only as collapsed edges between cells and
    // the table edge.  We still need the *raw* border for collapse resolution.
    let raw_border = sanitize_border(&style);
    let border = if is_collapse {
        EdgeSizes::default()
    } else {
        raw_border
    };
    let h_pb = horizontal_pb(&padding, &border);
    let v_pb = vertical_pb(&padding, &border);

    // Resolve margins (before width, since auto width depends on margins).
    let margin = input
        .assigned
        .resolved_margins(&style, input.basis.inline().unwrap_or(0.0));
    let h_margin = margin.left + margin.right;

    let assigned_inline = input.assigned.axis(is_horizontal_wm).used;
    let assigned_block = input.assigned.axis(!is_horizontal_wm);
    // Resolve table width.
    let content_width = assigned_inline.unwrap_or_else(|| {
        elidex_layout_block::resolve_content_width(&style, input, h_pb, h_margin)
    });

    if depth >= MAX_LAYOUT_DEPTH {
        let lb = build_table_layout_box(
            &padding,
            &border,
            &margin,
            Point::new(
                offset_x + margin.left + border.left + padding.left,
                offset_y + margin.top + border.top + padding.top,
            ),
            input.assigned.axis(true).used.unwrap_or(0.0),
            input.assigned.axis(false).used.unwrap_or(0.0),
            None,
        );
        dom.set_layout_box(entity, lb.clone());
        return lb.into();
    }

    let explicit_height = || {
        elidex_layout_block::resolve_explicit_height(&style, containing_height, &padding, &border)
    };

    let content_x = offset_x + margin.left + border.left + padding.left;
    let mut cursor_y = offset_y + margin.top + border.top + padding.top;

    // Fixup, rows and the grid come first: nothing is measured on loose table parts.
    let structure::TableStructure {
        children,
        captions,
        row_groups,
        rows: mut all_rows,
        cells,
        num_cols,
        num_rows,
    } = structure::table_structure(dom, entity);

    // Partition captions by position relative to the table grid.
    // CSS Tables L3 §4.1: `top`/`bottom` are physical; `block-start`/`block-end`
    // are logical (mapped through writing mode).
    // In horizontal-tb: top = before, bottom = after.
    // In vertical modes: top ≠ block-start; `top` stays physical (rendered
    // before the table in the block flow if it coincides with block-start).
    // `block-start`/`block-end` always map correctly regardless of writing mode.
    let (captions_top, captions_bottom): (Vec<Entity>, Vec<Entity>) =
        captions.into_iter().partition(|&cap| {
            let cs = elidex_layout_block::get_style(dom, cap);
            // CSS Tables L3 §4.1: top/block-start = before, bottom/block-end = after.
            // In vertical modes, CSS 2.1 §17.4.1 treats top/bottom as
            // block-start/block-end equivalents for layout flow purposes.
            matches!(cs.caption_side, CaptionSide::Top | CaptionSide::BlockStart)
        });

    // Layout top captions (only in the first fragment).
    // CSS 2.1 §17.4.1: captions are rendered before/after the table grid.
    // In continuation fragments, captions are omitted.
    let mut caption_top_height = 0.0;
    if !is_continuation {
        for &cap in &captions_top {
            let cap_input = LayoutInput {
                available_height_if_indefinite: None,
                basis: elidex_layout_block::PercentageBasis::from_size(
                    CssSize::width_only(content_width),
                    child_flow,
                ),
                item_context: elidex_layout_block::ItemContext::NormalFlow,
                assigned: elidex_layout_block::UsedAssignment::default(),
                containing: CssSize::width_only(content_width),
                offset: Point::new(content_x, cursor_y),
                font_db,
                depth: depth + 1,
                float_ctx: None,
                scroll_limits: input.scroll_limits,
                viewport: None,
                fragmentainer: None,
                break_token: None,
                subgrid: None,
                layout_generation: input.layout_generation,
                is_probe: input.is_probe,
            };
            let cap_lb = dispatch.layout(dom, cap, &cap_input).layout_box;
            caption_top_height += box_total_height(&cap_lb);
            dom.set_layout_box(cap, cap_lb);
        }
        cursor_y += caption_top_height;
    }

    // Identify thead/tfoot row groups for repetition in continuation fragments
    // (CSS 2.1 §17.5.4).
    let thead_entity = bt_thead_entity.or_else(|| {
        row_groups
            .iter()
            .find(|&&rg| {
                let rg_style = elidex_layout_block::get_style(dom, rg);
                rg_style.display == Display::TableHeaderGroup
            })
            .copied()
    });
    let tfoot_entity = bt_tfoot_entity.or_else(|| {
        row_groups
            .iter()
            .find(|&&rg| {
                let rg_style = elidex_layout_block::get_style(dom, rg);
                rg_style.display == Display::TableFooterGroup
            })
            .copied()
    });

    // The grid can be cut to fewer rows; nothing after it may name a row past the cut.
    let placed = structure::placed_rows(num_cols, num_rows);
    tracks::drop_unplaced(dom, &row_groups, &mut all_rows, placed);

    // Invariant: build_cell_grid guarantees cell indices are within bounds.
    debug_assert!(cells
        .iter()
        .all(|c| c.col < num_cols.max(1) && c.row < num_rows.max(1)));

    // A caption may contain positioned descendants even when the grid has
    // no cells. Finish both paths against the final table padding box.
    let finish_table =
        |dom: &mut EcsDom,
         lb: LayoutBox,
         y: f32,
         mut positions: std::collections::HashMap<Entity, Point>| {
            dom.set_layout_box(entity, lb.clone());
            positions.extend(
                elidex_layout_block::positioned::collect_abspos_static_positions(
                    dom,
                    &children,
                    Point::new(content_x, y),
                ),
            );
            let mut outcome = elidex_layout_block::LayoutOutcome::from(lb);
            if !input.is_probe
                && (dom.get_parent(entity).is_none()
                    || elidex_layout_block::positioned::owns_positioned_descendants(&style))
            {
                let env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
                elidex_layout_block::positioned::layout_positioned_children(
                    dom,
                    entity,
                    &outcome.layout_box.padding_box(),
                    &positions,
                    &env,
                );
            } else {
                outcome.static_positions = positions;
            }
            outcome
        };

    if num_cols == 0 || num_rows == 0 {
        // Empty table.
        let width = input.assigned.axis(true).used.unwrap_or_else(|| {
            let natural = if is_horizontal_wm {
                content_width
            } else if !style.width.is_auto() {
                elidex_layout_block::resolve_content_width(&style, input, h_pb, h_margin)
            } else {
                0.0
            };
            helpers::constrain_empty_extent(
                natural,
                &style.min_width,
                &style.max_width,
                input.basis.size.width,
                h_pb,
                style.box_sizing,
            )
        });
        let height = input.assigned.axis(false).used.unwrap_or_else(|| {
            let natural = explicit_height()
                .unwrap_or(caption_top_height)
                .max(caption_top_height);
            helpers::constrain_empty_extent(
                natural,
                &style.min_height,
                &style.max_height,
                containing_height,
                v_pb,
                style.box_sizing,
            )
        });
        let lb = build_table_layout_box(
            &padding,
            &border,
            &margin,
            Point::new(content_x, offset_y + margin.top + border.top + padding.top),
            width,
            height,
            None,
        );
        return finish_table(dom, lb, cursor_y, std::collections::HashMap::new());
    }

    let spacing_h = if is_collapse {
        0.0
    } else {
        style.border_spacing_h
    };
    let spacing_v = if is_collapse {
        0.0
    } else {
        style.border_spacing_v
    };

    // Calculate spacing overhead.
    let spacing_overhead_h = spacing_h * (num_cols + 1) as f32;
    let available_for_cols = (content_width - spacing_overhead_h).max(0.0);

    // Collect cell styles for collapse resolution.
    let cell_styles: Vec<ComputedStyle> = cells
        .iter()
        .map(|c| elidex_layout_block::get_style(dom, c.entity))
        .collect();

    // Collect row and row-group styles for collapsed border resolution.
    let row_styles: Vec<ComputedStyle> = all_rows
        .iter()
        .map(|ri| elidex_layout_block::get_style(dom, ri.entity))
        .collect();
    let row_group_infos = collect_row_group_infos(dom, &all_rows);

    // Extract <col>/<colgroup> widths and border styles in a single walk
    // (CSS 2.1 §17.5.2.1 + §17.6.2.1).
    let (col_element_widths, col_border_styles, col_group_border_infos) =
        collect_col_info(dom, &children, num_cols, available_for_cols);

    // Resolve collapsed borders if needed.
    let collapsed_borders: Vec<CollapsedBorders> = if is_collapse {
        resolve_collapsed_borders(
            &cells,
            &cell_styles,
            &style,
            &row_styles,
            &row_group_infos,
            &col_border_styles,
            &col_group_border_infos,
            num_cols,
            num_rows,
        )
    } else {
        vec![CollapsedBorders::default(); cells.len()]
    };

    // Determine column widths.
    let col_input = TableColumnInput {
        style: &style,
        cell_flow: child_flow,
        cells: &cells,
        cell_styles: &cell_styles,
        collapsed_borders: &collapsed_borders,
        col_element_widths: &col_element_widths,
        num_cols,
        available_for_cols,
        is_collapse,
    };
    let table_env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
    let col_widths = compute_column_widths(dom, &col_input, &table_env);

    let total_table_width = col_widths.iter().sum::<f32>() + spacing_overhead_h;
    // A fitted table must enclose its used columns and both outer spacing edges.
    let content_width = if assigned_inline.is_some()
        && matches!(
            input.assigned.fit,
            elidex_layout_block::FitTarget::GridArea(_)
                | elidex_layout_block::FitTarget::ShrinkToFit(_)
        ) {
        content_width.max(total_table_width)
    } else {
        content_width
    };

    // CSS 2 §§8.4, 10.1, 17.4: the table wrapper contains static cells.
    // Column slots supply available space, while the wrapper encloses the grid.
    let wrapper_inline = content_width + if is_horizontal_wm { h_pb } else { v_pb };
    let cell_basis = |block| {
        if is_horizontal_wm {
            elidex_layout_block::PercentageBasis::new(Some(wrapper_inline), block, child_flow)
        } else {
            elidex_layout_block::PercentageBasis::new(block, Some(wrapper_inline), child_flow)
        }
    };

    // Pre-compute the table's explicit content height for cell percentage-height
    // resolution (CSS 2.1 §17.5.3). If the table has an explicit height, cell
    // percentage heights resolve against the content-box height; otherwise auto.
    let table_explicit_height = assigned_block.reference_or_else(explicit_height);
    let used_height = assigned_block.used.or(table_explicit_height);

    // Compute row heights by laying out each cell with its resolved column width.
    let mut row_heights = vec![0.0_f32; num_rows];
    let mut cell_layout_boxes: Vec<LayoutBox> = Vec::with_capacity(cells.len());

    for (i, cell) in cells.iter().enumerate() {
        // Calculate cell available width (sum of spanned columns + spacing between).
        let cell_width = cell_available_width(&col_widths, cell, spacing_h, num_cols);

        // Layout the cell content (using block layout).
        // Pass table explicit height as containing_height so cell percentage
        // heights resolve correctly (CSS 2.1 §17.5.3).
        let cell_input = LayoutInput {
            available_height_if_indefinite: None,
            basis: cell_basis(table_explicit_height),
            item_context: elidex_layout_block::ItemContext::NormalFlow,
            assigned: cell_box::assignment(
                &cell_styles[i],
                cell_width,
                wrapper_inline,
                is_horizontal_wm,
            ),
            containing: CssSize {
                width: cell_width,
                height: table_explicit_height,
            },
            offset: Point::ZERO, // temporary position, will be set later
            font_db,
            depth: depth + 1,
            float_ctx: None,
            scroll_limits: input.scroll_limits,
            viewport: None,
            fragmentainer: None,
            break_token: None,
            subgrid: None,
            layout_generation: input.layout_generation,
            // Height-probe pass (temporary position) — a throwaway measurement
            // re-laid definitively below at the final position, so a multicol in
            // this cell must NOT write the fragment-tree store here (P1); else it
            // would append duplicate per-column box fragments alongside the final
            // pass's. Same posture as flex's measure pass (`..LayoutInput::probe`).
            is_probe: true,
        };
        let measured = dispatch.layout(dom, cell.entity, &cell_input);
        let mut cell_lb = measured.layout_box;
        // CSS 2 §17.5.3. A specified cell height is a minimum for the
        // row, including when this extent is distributed across spans.
        if let Some(natural) = measured.natural_block_size {
            let extent = if cell_styles[i].writing_mode.is_horizontal() {
                &mut cell_lb.content.size.height
            } else {
                &mut cell_lb.content.size.width
            };
            *extent = extent.max(natural);
        }

        let cell_total_height = cell_box::block_extent(&cell_lb, is_horizontal_wm);

        // Only single-row cells contribute to row height directly.
        if cell.rowspan == 1 {
            row_heights[cell.row] = row_heights[cell.row].max(cell_total_height);
        }

        cell_layout_boxes.push(cell_lb);
    }

    // Pre-compute per-cell baselines to avoid repeated computation.
    let cell_baselines: Vec<f32> = cell_layout_boxes
        .iter()
        .map(|cell| cell_baseline(cell, wm))
        .collect();

    // CSS Tables 3 §3.10.2: a spanning cell contributes its baseline to
    // its first row, but no height below it until span distribution.
    let mut row_baselines = vec![0.0_f32; num_rows];
    let mut below = vec![0.0_f32; num_rows];
    let mut first_has_baseline = false;
    for (i, cell) in cells.iter().enumerate() {
        if cell_styles[i].vertical_align == VerticalAlign::Baseline {
            let row = cell.row;
            first_has_baseline |= row == 0;
            row_baselines[row] = row_baselines[row].max(cell_baselines[i]);
            if cell.rowspan == 1 {
                let height = cell_box::block_extent(&cell_layout_boxes[i], is_horizontal_wm);
                below[row] = below[row].max(height - cell_baselines[i]);
            }
        }
    }
    for r in 0..num_rows {
        row_heights[r] = row_heights[r].max(row_baselines[r] + below[r]);
    }

    // Handle rowspan: if spanning rows don't have enough combined height,
    // distribute the deficit evenly across all spanned rows (CSS 2.1 §17.5.3).
    for (i, cell) in cells.iter().enumerate() {
        if cell.rowspan > 1 {
            let cell_total_height = cell_box::block_extent(&cell_layout_boxes[i], is_horizontal_wm);
            let span_end = span_end_row(cell, num_rows);
            let spanned_height: f32 = row_heights[cell.row..span_end].iter().sum::<f32>()
                + spacing_v * (cell.rowspan as f32 - 1.0);
            if cell_total_height > spanned_height {
                let deficit = cell_total_height - spanned_height;
                let span_count = (span_end - cell.row) as f32;
                if span_count <= 0.0 {
                    continue; // Safety: avoid div/0 on degenerate span
                }
                let per_row = deficit / span_count;
                for h in &mut row_heights[cell.row..span_end] {
                    *h += per_row;
                }
            }
        }
    }

    // Height redistribution (CSS 2.1 §17.5.3): if the table has an explicit
    // height larger than the sum of row heights, distribute the surplus
    // proportionally across rows.
    let pre_redistribution_row_height: f32 =
        row_heights.iter().sum::<f32>() + spacing_v * (num_rows as f32 + 1.0);
    let min_for_redistribution = caption_top_height + pre_redistribution_row_height;
    let redistribution_height = used_height.unwrap_or(min_for_redistribution);
    if redistribution_height > min_for_redistribution {
        let surplus = redistribution_height - min_for_redistribution;
        redistribute_surplus(&mut row_heights, surplus);
    }

    // --- Table fragmentation (CSS 2.1 §17.5.4) ---
    // CSS Fragmentation L3 §4: counter-increment should only happen on the first
    // fragment. CSS counters are not yet implemented (planned for G11), so this
    // constraint is currently satisfied by default.
    let (result_break_token, propagated_break_before, propagated_break_after) =
        if let Some(&frag) = input.fragmentainer {
            compute_table_fragmentation(
                dom,
                entity,
                &all_rows,
                &row_heights,
                spacing_v,
                frag,
                resume_row,
                thead_entity,
                tfoot_entity,
            )
        } else {
            (None, None, None)
        };

    // Position cells.
    // Compute column x offsets.
    // RTL: columns flow right-to-left, so we mirror the LTR offsets.
    let mut col_x_offsets = vec![0.0_f32; num_cols];
    let mut x = spacing_h;
    for c in 0..num_cols {
        if is_rtl {
            // Mirror: place rightmost column first.
            col_x_offsets[c] = total_table_width - x - col_widths[c];
        } else {
            col_x_offsets[c] = x;
        }
        x += col_widths[c] + spacing_h;
    }

    // Compute row y offsets.
    let mut row_y_offsets = vec![0.0_f32; num_rows];
    let mut y = spacing_v;
    for r in 0..num_rows {
        row_y_offsets[r] = y;
        y += row_heights[r] + spacing_v;
    }

    let table_content_height_from_rows = y;

    let mut pending = std::collections::HashMap::new();
    let mut lowest_content_edge = 0.0_f32;
    // Now position each cell with final coordinates.
    // CSS 2.1 §17.1: in horizontal-tb, columns = inline (X), rows = block (Y).
    // In vertical modes, columns = inline (Y), rows = block (X).
    for (i, cell) in cells.iter().enumerate() {
        // The column of the cell that is first from the left (from the top, in vertical modes).
        let first_col = if is_rtl {
            span_end_col(cell, num_cols) - 1
        } else {
            cell.col
        };
        let col_offset = col_x_offsets[first_col];
        let row_offset = row_y_offsets[cell.row];

        let cell_width = cell_available_width(&col_widths, cell, spacing_h, num_cols);

        // Calculate cell height (sum of spanned rows + internal spacing).
        let span_end = span_end_row(cell, num_rows);
        let cell_height: f32 = row_heights[cell.row..span_end].iter().sum::<f32>()
            + spacing_v * (cell.rowspan as f32 - 1.0).max(0.0);

        // Map logical table coordinates to physical coordinates.
        let (cell_x, cell_y) = if is_horizontal_wm {
            (content_x + col_offset, cursor_y + row_offset)
        } else {
            // Vertical: columns → Y (inline), rows → X (block).
            (cursor_y + row_offset, content_x + col_offset)
        };

        // In vertical modes, the cell's physical width/height are swapped.
        let (cell_phys_w, cell_phys_h) = if is_horizontal_wm {
            (cell_width, cell_height)
        } else {
            (cell_height, cell_width)
        };

        // Re-layout cell at correct position.
        let cell_relayout_input = LayoutInput {
            available_height_if_indefinite: None,
            basis: cell_basis(Some(cell_height)),
            item_context: elidex_layout_block::ItemContext::TableCell,
            assigned: cell_box::assignment(
                &cell_styles[i],
                cell_width,
                wrapper_inline,
                is_horizontal_wm,
            ),
            containing: CssSize::definite(cell_phys_w, cell_phys_h),
            offset: Point::new(cell_x, cell_y),
            font_db,
            depth: depth + 1,
            float_ctx: None,
            scroll_limits: input.scroll_limits,
            viewport: None,
            fragmentainer: None,
            break_token: None,
            subgrid: None,
            layout_generation: input.layout_generation,
            is_probe: input.is_probe,
        };
        let outcome = dispatch.layout(dom, cell.entity, &cell_relayout_input);
        let mut cell_lb = outcome.layout_box;
        // CSS Tables 3 §§3.10.2, 3.10.6. Align the contents using the final pass.
        // Orthogonal cells use their inline extent along the table's block axis.
        let (start, used, end) = cell_edges(&cell_lb, wm);
        let natural = if cell_styles[i].writing_mode.is_horizontal() == is_horizontal_wm {
            outcome.natural_block_size.unwrap_or(used)
        } else {
            used
        };
        let free = (cell_height - start - natural - end).max(0.0);
        let va_offset = match cell_styles[i].vertical_align {
            VerticalAlign::Top => 0.0,
            VerticalAlign::Middle => free / 2.0,
            VerticalAlign::Bottom => free,
            // CSS 2 §17.5.3. Other alignment values act as baseline.
            _ => (row_baselines[cell.row] - cell_baselines[i]).max(0.0),
        };
        // CSS Tables 3 §3.10.2. Before filling the slot, record the lowest
        // aligned content edge of the first row for the table-root baseline.
        if cell.row == 0 && !first_has_baseline {
            lowest_content_edge = lowest_content_edge.max(start + va_offset + natural);
        }
        let delta = cell_box::fill_rows(
            dom,
            cell.entity,
            &mut cell_lb,
            cell_height,
            cell_box::Alignment {
                wm,
                free,
                offset: va_offset,
            },
            input.is_probe,
        );
        let padding_box = cell_lb.padding_box();
        dom.set_layout_box(cell.entity, cell_lb);
        if !input.is_probe {
            // CSS Position 3 §2.1. The padding box is final now. Only the
            // hypothetical in-flow positions move with vertical alignment.
            let mut positions = outcome.static_positions;
            for point in positions.values_mut() {
                *point += delta;
            }
            if elidex_layout_block::positioned::owns_positioned_descendants(&cell_styles[i]) {
                let env =
                    elidex_layout_block::LayoutEnv::from_input(&cell_relayout_input, dispatch);
                elidex_layout_block::positioned::layout_positioned_children(
                    dom,
                    cell.entity,
                    &padding_box,
                    &positions,
                    &env,
                );
            } else {
                pending.extend(positions);
            }
        }
    }

    // The rows span the columns and the spacing between them, without the outer spacing.
    let inline_extent = (total_table_width - 2. * spacing_h).max(0.);
    tracks::RowTracks {
        inline: (content_x + spacing_h, inline_extent),
        block_origin: cursor_y,
        offsets: &row_y_offsets,
        heights: &row_heights,
        horizontal: is_horizontal_wm,
        layout_generation: input.layout_generation,
    }
    .set_boxes(dom, &all_rows);

    // Rows and row groups are sized here, without child dispatch. Finish
    // their positioned descendants once the cell coordinates are final.
    if !input.is_probe {
        let env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
        let owners = structure::positioned_row_owners(dom, &all_rows, num_rows);
        for structure::RowOwner {
            entity: owner,
            rows,
        } in owners
        {
            let offset = row_y_offsets[rows.start];
            let extent = row_y_offsets[rows.end - 1] + row_heights[rows.end - 1] - offset;
            let area = if is_horizontal_wm {
                elidex_plugin::Rect::new(
                    content_x + spacing_h,
                    cursor_y + offset,
                    inline_extent,
                    extent,
                )
            } else {
                elidex_plugin::Rect::new(
                    cursor_y + offset,
                    content_x + spacing_h,
                    extent,
                    inline_extent,
                )
            };
            elidex_layout_block::positioned::layout_positioned_children(
                dom, owner, &area, &pending, &env,
            );
        }
    }

    // Advance cursor past the table rows.
    cursor_y += table_content_height_from_rows;

    // Layout bottom captions after table rows (only in the last fragment or unfragmented).
    let mut caption_bottom_height = 0.0;
    if result_break_token.is_none() && !is_continuation {
        for &cap in &captions_bottom {
            let cap_input = LayoutInput {
                available_height_if_indefinite: None,
                basis: elidex_layout_block::PercentageBasis::from_size(
                    CssSize::width_only(content_width),
                    child_flow,
                ),
                item_context: elidex_layout_block::ItemContext::NormalFlow,
                assigned: elidex_layout_block::UsedAssignment::default(),
                containing: CssSize::width_only(content_width),
                offset: Point::new(content_x, cursor_y),
                font_db,
                depth: depth + 1,
                float_ctx: None,
                scroll_limits: input.scroll_limits,
                viewport: None,
                fragmentainer: None,
                break_token: None,
                subgrid: None,
                layout_generation: input.layout_generation,
                is_probe: input.is_probe,
            };
            let cap_lb = dispatch.layout(dom, cap, &cap_input).layout_box;
            caption_bottom_height += box_total_height(&cap_lb);
            cursor_y += box_total_height(&cap_lb);
            dom.set_layout_box(cap, cap_lb);
        }
    }

    // Determine final table height.
    let total_caption_height = caption_top_height + caption_bottom_height;
    let min_content_height = total_caption_height + table_content_height_from_rows;
    let preferred = used_height.unwrap_or(min_content_height);
    // CSS 2.1 §17.5.3: rows and captions set a minimum for the table's preferred height.
    let established = if is_horizontal_wm {
        input.assigned.content.height
    } else {
        input.assigned.content.width
    };
    let mut content_height = established.unwrap_or_else(|| preferred.max(min_content_height));

    // If fragmentation produced a break, clamp content height to consumed size.
    if let Some(ref bt) = result_break_token {
        content_height = content_height.min(bt.consumed_block_size + caption_top_height);
    }

    let table_baseline = row_baselines.first().map(|&baseline| {
        let first = if first_has_baseline {
            baseline
        } else {
            lowest_content_edge
        };
        caption_top_height + spacing_v + first
    });

    // In vertical modes, the table's physical dimensions are swapped:
    // content_width (column widths, inline axis) becomes the physical height,
    // content_height (row heights, block axis) becomes the physical width.
    let (final_content_w, final_content_h) = if is_horizontal_wm {
        (content_width, content_height)
    } else {
        (content_height, content_width)
    };
    let lb = build_table_layout_box(
        &padding,
        &border,
        &margin,
        Point::new(content_x, offset_y + margin.top + border.top + padding.top),
        final_content_w,
        final_content_h,
        table_baseline,
    );
    let mut outcome = finish_table(dom, lb, cursor_y, pending);
    outcome.break_token = result_break_token;
    outcome.propagated_break_before = propagated_break_before;
    outcome.propagated_break_after = propagated_break_after;
    outcome
}

use fragment::compute_table_fragmentation;
