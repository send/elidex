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
mod intrinsic;
mod row_heights;
mod structure;
mod tracks;

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{
    block::{inline_geometry, AxisSizing, InlineGeometry},
    block_pb, inline_pb, sanitize_border, BreakTokenData, FormattingDispatch, LayoutInput,
    MAX_LAYOUT_DEPTH,
};
use elidex_plugin::{
    BorderCollapse, CaptionSide, ComputedStyle, CssSize, Direction, Display, EdgeSizes, LayoutBox,
    Point, Size, VerticalAlign, Visibility, WritingModeContext,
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
    build_table_layout_box, cell_sizes, collect_col_info, column_spacing, compute_column_widths,
    layout_caption, TableColumnInput,
};
pub use intrinsic::compute_table_intrinsic;
use intrinsic::table_sizes;
use row_heights::{final_heights, share_spans, RowSize, Span};
pub use structure::{fixup_table, in_left_out_table, visit_table_text_boxes, TableDispatch};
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
    let i_pb = inline_pb(&wm, &padding, &border);
    let b_pb = block_pb(&wm, &padding, &border);

    let InlineGeometry {
        size: mut content_inline,
        mut margin,
        ..
    } = inline_geometry(&style, input, i_pb, None);
    let assigned_inline = input.assigned.axis(is_horizontal_wm).used;
    let assigned_block = input.assigned.axis(!is_horizontal_wm);
    let mut content_origin = Point::new(
        offset_x + margin.left + border.left + padding.left,
        offset_y + margin.top + border.top + padding.top,
    );
    // The point at `inline` and `block`, along the table's own axes.
    let point = |inline, block| {
        if is_horizontal_wm {
            Point::new(inline, block)
        } else {
            Point::new(block, inline)
        }
    };

    if depth >= MAX_LAYOUT_DEPTH {
        let lb = build_table_layout_box(
            &padding,
            &border,
            &margin,
            content_origin,
            input.assigned.axis(true).used.unwrap_or(0.0),
            input.assigned.axis(false).used.unwrap_or(0.0),
            None,
        );
        dom.put_output(entity, lb.clone(), input.placement());
        return lb.into();
    }

    let Size { width, height } = input.basis.size;
    let (inline_reference, block_reference) = if is_horizontal_wm {
        (width, height)
    } else {
        (height, width)
    };
    let block_axis = AxisSizing::for_box(&style, input.assigned, !is_horizontal_wm);
    let explicit_block = || block_axis.specified(block_reference, b_pb);

    let fixes = fixup::fixes_inside_layout(dom, entity);
    // Fixup, rows and the grid come first: nothing is measured on loose table parts.
    let structure = structure::table_structure(dom, entity, fixes);
    // The cells are measured once, for the width of the table and for its columns.
    let table_env = elidex_layout_block::LayoutEnv::from_input(input, dispatch);
    let sizes = cell_sizes(dom, &style, &structure.cells, child_flow, &table_env);
    if assigned_inline.is_none() {
        // CSS Tables 3 §3.9.1. An `auto` width is at most what the margins, border and padding
        // leave of the containing block: §3.9.1 does not name the margins, and they are those of
        // the wrapper box (CSS 2 §17.4). The maximum limits the width before the content does.
        let content = table_sizes(dom, &style, child_flow, &structure, &sizes, &table_env);
        let axis = AxisSizing::for_box(&style, input.assigned, is_horizontal_wm);
        if axis.specified(inline_reference, i_pb).is_none() {
            let auto = content_inline.min(content.max_content);
            content_inline = axis.constrained(auto, inline_reference, i_pb);
        }
        content_inline = content_inline.max(content.min_content);
        let solved = inline_geometry(&style, input, i_pb, Some(content_inline)).margin;
        content_origin.x += solved.left - margin.left;
        content_origin.y += solved.top - margin.top;
        margin = solved;
    }

    // The start of the content along the inline axis, and that of the wrapper box, whose
    // inline extent is the border box of the grid (CSS 2 §17.4). `cursor` runs along the
    // block axis.
    let (inline_start, wrapper_start, mut cursor) = if is_horizontal_wm {
        (content_origin.x, offset_x + margin.left, content_origin.y)
    } else {
        (content_origin.y, offset_y + margin.top, content_origin.x)
    };

    let structure::TableStructure {
        children,
        captions,
        row_groups,
        rows: mut all_rows,
        cells,
        num_cols,
        num_rows,
    } = structure;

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
    let mut caption_top_height = 0.0;
    if !is_continuation {
        for &cap in &captions_top {
            let extent = layout_caption(
                dom,
                cap,
                input,
                child_flow,
                content_inline + i_pb,
                point(wrapper_start, cursor),
                dispatch,
            );
            caption_top_height += extent;
            cursor += extent;
        }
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
    tracks::drop_unplaced(dom, &row_groups, &mut all_rows, placed, input.placement());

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
            dom.put_output(entity, lb.clone(), input.placement());
            positions.extend(
                elidex_layout_block::positioned::collect_abspos_static_positions(
                    dom,
                    &children,
                    point(inline_start, y),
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
        let block = assigned_block.used.unwrap_or_else(|| {
            let grid = explicit_block().unwrap_or(0.0);
            caption_top_height + block_axis.constrained(grid, block_reference, b_pb)
        });
        let (width, height) = if is_horizontal_wm {
            (content_inline, block)
        } else {
            (block, content_inline)
        };
        let lb = build_table_layout_box(
            &padding,
            &border,
            &margin,
            content_origin,
            width,
            height,
            None,
        );
        return finish_table(dom, lb, cursor, std::collections::HashMap::new());
    }

    let spacing_h = column_spacing(&style);
    let spacing_v = if is_collapse {
        0.0
    } else {
        style.border_spacing_v
    };

    // Calculate spacing overhead.
    let spacing_overhead_h = spacing_h * (num_cols + 1) as f32;
    let available_for_cols = (content_inline - spacing_overhead_h).max(0.0);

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
        collect_col_info(dom, &children, num_cols, Some(available_for_cols));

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
    let col_widths = compute_column_widths(&col_input, sizes);

    let total_table_width = col_widths.iter().sum::<f32>() + spacing_overhead_h;
    // A fitted table must enclose its used columns and both outer spacing edges.
    let content_inline = if assigned_inline.is_some()
        && matches!(
            input.assigned.fit,
            elidex_layout_block::FitTarget::GridArea(_)
                | elidex_layout_block::FitTarget::ShrinkToFit(_)
        ) {
        content_inline.max(total_table_width)
    } else {
        content_inline
    };

    // CSS 2 §§8.4, 10.1, 17.4: the table wrapper contains static cells.
    // Column slots supply available space, while the wrapper encloses the grid.
    let wrapper_inline = content_inline + i_pb;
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
    let table_explicit_height = assigned_block.reference_or_else(explicit_block);
    // The height that the rows share. That of the content was found without a height, so it is
    // none.
    let known_height = assigned_block.known_or_else(explicit_block);
    let block_sizing = |style| AxisSizing::new(style, !is_horizontal_wm);
    let percentage_of_known = |style| {
        let sizing = block_sizing(style);
        let size = sizing.specified(known_height, 0.0);
        size.filter(|_| sizing.specified(None, 0.0).is_none())
    };

    // Measure each cell with its resolved column width.
    let mut cell_layout_boxes: Vec<LayoutBox> = Vec::with_capacity(cells.len());

    for (i, cell) in cells.iter().enumerate() {
        // Calculate cell available width (sum of spanned columns + spacing between).
        let cell_width = cell_available_width(&col_widths, cell, spacing_h, num_cols);

        // CSS Tables 3 §3.10.2: a cell with a percentage of a known height is measured at
        // `auto`; the percentage comes in with the reference size of its row. The other cells
        // still get the height (`#11-table-first-pass-percentage-height-basis`).
        let by_percentage = percentage_of_known(&cell_styles[i]).is_some();
        let reference = table_explicit_height.filter(|_| !by_percentage);
        // The inline axis of an orthogonal cell takes no more than the width of the cell.
        let orthogonal = is_horizontal_wm && !cell_styles[i].writing_mode.is_horizontal();
        let space = known_height.map(|height| height.min(cell_width));
        let cell_input = LayoutInput {
            available_height_if_indefinite: None,
            basis: cell_basis(reference),
            item_context: if by_percentage {
                elidex_layout_block::ItemContext::TableCellMeasure
            } else {
                elidex_layout_block::ItemContext::NormalFlow
            },
            assigned: cell_box::assignment(
                &cell_styles[i],
                cell_width,
                wrapper_inline,
                is_horizontal_wm,
            ),
            containing: CssSize {
                width: cell_width,
                height: if orthogonal { space } else { reference },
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

        cell_layout_boxes.push(cell_lb);
    }

    // Pre-compute per-cell baselines to avoid repeated computation.
    let cell_baselines: Vec<f32> = cell_layout_boxes
        .iter()
        .map(|cell| cell_baseline(cell, wm))
        .collect();

    // The sizes of the rows (CSS Tables 3 §3.10.1, §3.10.5). A percentage counts in the
    // reference sizes only, in a table of known height. A cell that spans one row sizes it; what
    // the others and the row groups lack is shared below.
    let mut rows = vec![RowSize::default(); num_rows];
    let mut spans = Vec::new();
    // CSS Tables 3 §3.10.2: a spanning cell contributes its baseline to
    // its first row, but no height below it until span distribution.
    let mut row_baselines = vec![0.0_f32; num_rows];
    let mut below = vec![0.0_f32; num_rows];
    let mut first_has_baseline = false;
    for (i, cell) in cells.iter().enumerate() {
        let row = cell.row;
        let extent = cell_box::block_extent(&cell_layout_boxes[i], is_horizontal_wm);
        let edges = cell_box::block_edges(&cell_layout_boxes[i], is_horizontal_wm);
        let stated = block_sizing(&cell_styles[i])
            .definite_content_size(known_height, edges)
            .map(|size| size + edges);
        if cell.rowspan > 1 {
            spans.push(Span {
                rows: row..span_end_row(cell, num_rows),
                base: extent,
                reference: stated.unwrap_or(0.0),
            });
        } else {
            rows[row].base = rows[row].base.max(extent);
            rows[row].raise(stated);
        }
        if cell_styles[i].vertical_align == VerticalAlign::Baseline {
            first_has_baseline |= row == 0;
            row_baselines[row] = row_baselines[row].max(cell_baselines[i]);
            if cell.rowspan == 1 {
                below[row] = below[row].max(extent - cell_baselines[i]);
            }
        }
    }
    // Padding does not apply to a row (CSS 2 §8.4), so `box-sizing` makes no difference.
    for (r, (row, style)) in rows.iter_mut().zip(&row_styles).enumerate() {
        row.base = row.base.max(row_baselines[r] + below[r]);
        row.collapsed = style.visibility == Visibility::Collapse;
        if row.collapsed {
            continue;
        }
        let sizing = block_sizing(style);
        let length = sizing.specified(None, 0.0).unwrap_or(0.0);
        row.base = row.base.max(length);
        row.raise(sizing.specified(known_height, 0.0));
    }
    // The length of a row group is ignored (CSS Tables 3 §3.10.2). No section says how its
    // percentage is divided: elidex takes the group as a cell that spans its rows.
    for group in &row_group_infos {
        if let Some(reference) = percentage_of_known(&group.style) {
            for row in &mut rows[group.start_row..group.end_row] {
                row.raise(Some(0.0));
            }
            spans.push(Span {
                rows: group.start_row..group.end_row,
                base: 0.0,
                reference,
            });
        }
    }
    share_spans(&mut rows, &spans, spacing_v);
    // The spacing is no part of what the rows share. The table's own height is without the
    // caption (CSS 2 §17.4); a height from the parent includes it.
    let caption = assigned_block.used.map_or(0.0, |_| caption_top_height);
    let around_rows = caption + spacing_v * (num_rows as f32 + 1.0);
    let row_heights = final_heights(&rows, known_height.map(|height| height - around_rows));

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
            (inline_start + col_offset, cursor + row_offset)
        } else {
            // Vertical: columns → Y (inline), rows → X (block).
            (cursor + row_offset, inline_start + col_offset)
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
        dom.put_output(cell.entity, cell_lb, input.placement());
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
        inline: (inline_start + spacing_h, inline_extent),
        block_origin: cursor,
        offsets: &row_y_offsets,
        heights: &row_heights,
        horizontal: is_horizontal_wm,
        layout_generation: input.layout_generation,
        placement: input.placement(),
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
                    inline_start + spacing_h,
                    cursor + offset,
                    inline_extent,
                    extent,
                )
            } else {
                elidex_plugin::Rect::new(
                    cursor + offset,
                    inline_start + spacing_h,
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
    cursor += table_content_height_from_rows;

    // Layout bottom captions after table rows, in the last fragment. One that does not fit
    // below the rows there stays in it (`#11-resumed-flex-grid-table-one-row-per-fragment`).
    let mut caption_bottom_height = 0.0;
    if result_break_token.is_none() {
        for &cap in &captions_bottom {
            let extent = layout_caption(
                dom,
                cap,
                input,
                child_flow,
                content_inline + i_pb,
                point(wrapper_start, cursor),
                dispatch,
            );
            caption_bottom_height += extent;
            cursor += extent;
        }
    }

    // Determine final table height.
    let total_caption_height = caption_top_height + caption_bottom_height;
    let min_content_height = total_caption_height + table_content_height_from_rows;
    // CSS 2.1 §17.5.3: rows and captions set a minimum for the table's preferred height.
    let preferred = assigned_block
        .used
        .unwrap_or_else(|| total_caption_height + known_height.unwrap_or(0.0));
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
    // content_inline (column widths, inline axis) becomes the physical height,
    // content_height (row heights, block axis) becomes the physical width.
    let (final_content_w, final_content_h) = if is_horizontal_wm {
        (content_inline, content_height)
    } else {
        (content_height, content_inline)
    };
    let lb = build_table_layout_box(
        &padding,
        &border,
        &margin,
        content_origin,
        final_content_w,
        final_content_h,
        table_baseline,
    );
    let mut outcome = finish_table(dom, lb, cursor, pending);
    outcome.break_token = result_break_token;
    outcome.propagated_break_before = propagated_break_before;
    outcome.propagated_break_after = propagated_break_after;
    outcome
}

use fragment::compute_table_fragmentation;
