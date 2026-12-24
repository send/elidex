//! Cell grid construction and occupancy tracking.
//!
//! Builds the (row, col) grid of table cells from the DOM, handling
//! colspan/rowspan, anonymous row wrapping, and WHATWG dimension limits.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::Display;

use crate::fixup::{fixup, Container};

// ---------------------------------------------------------------------------
// Table dimension limits (WHATWG §4.9.11)
// ---------------------------------------------------------------------------

/// Maximum number of columns in a table (WHATWG colspan max).
pub(crate) const MAX_TABLE_COLS: usize = 1000;

/// Maximum number of rows in a table (WHATWG rowspan max).
pub(crate) const MAX_TABLE_ROWS: usize = 65534;

/// Maximum cells in the occupancy grid (~4 MB budget for `Vec<bool>`).
/// Tables exceeding this threshold are row-truncated.
pub(crate) const MAX_OCCUPANCY_CELLS: usize = 4_000_000;

// ---------------------------------------------------------------------------
// CellInfo
// ---------------------------------------------------------------------------

/// Metadata for a single table cell.
#[derive(Clone)]
pub(crate) struct CellInfo {
    pub(crate) entity: Entity,
    pub(crate) col: usize,
    pub(crate) row: usize,
    pub(crate) colspan: u32,
    pub(crate) rowspan: u32,
}

// ---------------------------------------------------------------------------
// Span helpers
// ---------------------------------------------------------------------------

/// End row (exclusive) of a cell's row span, clamped to table bounds.
#[inline]
#[must_use]
pub(crate) fn span_end_row(cell: &CellInfo, num_rows: usize) -> usize {
    cell.row.saturating_add(cell.rowspan as usize).min(num_rows)
}

/// End column (exclusive) of a cell's column span, clamped to table bounds.
#[inline]
#[must_use]
pub(crate) fn span_end_col(cell: &CellInfo, num_cols: usize) -> usize {
    cell.col.saturating_add(cell.colspan as usize).min(num_cols)
}

// ---------------------------------------------------------------------------
// Row group sorting
// ---------------------------------------------------------------------------

/// Sort row groups into header/body/footer order (CSS 2.1 §17.2.1).
///
/// Returns `(headers, bodies, footers)`.
pub(crate) fn sort_row_groups(
    dom: &EcsDom,
    row_groups: &[Entity],
) -> (Vec<Entity>, Vec<Entity>, Vec<Entity>) {
    let mut headers = Vec::new();
    let mut bodies = Vec::new();
    let mut footers = Vec::new();
    for &rg in row_groups {
        let rg_style = elidex_layout_block::get_style(dom, rg);
        match rg_style.display {
            Display::TableHeaderGroup => headers.push(rg),
            Display::TableFooterGroup => footers.push(rg),
            _ => bodies.push(rg),
        }
    }
    (headers, bodies, footers)
}

// ---------------------------------------------------------------------------
// Row collection
// ---------------------------------------------------------------------------

/// Collect all rows from row groups and direct rows, with row-group boundary info.
///
/// Row groups are ordered: thead first, then tbody, then tfoot.
/// Direct rows follow after all row-group rows.
///
/// Non-row children within a row group are wrapped in anonymous rows
/// (CSS 2.1 §17.2.1 Stage 2 Rule 2).
///
/// Each returned `RowInfo` records which row-group the row belongs to
/// (via `group_end_row`), needed for rowspan=0 resolution.
pub(crate) fn collect_all_rows(
    dom: &mut EcsDom,
    row_groups: &[Entity],
    direct_rows: &[Entity],
) -> Vec<RowInfo> {
    let groups = sort_row_groups(dom, row_groups);
    collect_sorted_rows(groups, direct_rows, |rg, rows| {
        // CSS 2.1 §17.2.1 Stage 2 Rule 2: wrap non-row children in anonymous rows.
        fixup(dom, rg, Container::RowGroup);
        append_group_rows(dom, rg, rows);
    })
}

/// Read the row boxes after layout, without repeating fixup.
pub(crate) fn fixed_rows(
    dom: &EcsDom,
    row_groups: &[Entity],
    direct_rows: &[Entity],
) -> Vec<RowInfo> {
    collect_sorted_rows(sort_row_groups(dom, row_groups), direct_rows, |rg, rows| {
        append_group_rows(dom, rg, rows);
    })
}

fn append_group_rows(dom: &EcsDom, rg: Entity, rows: &mut Vec<RowInfo>) {
    for child in dom.composed_children(rg) {
        if elidex_layout_block::get_style(dom, child).display == Display::TableRow {
            rows.push(RowInfo {
                entity: child,
                group: Some(rg),
                group_end_row: 0,
            });
        }
    }
}

fn collect_sorted_rows(
    (headers, bodies, footers): (Vec<Entity>, Vec<Entity>, Vec<Entity>),
    direct_rows: &[Entity],
    mut append: impl FnMut(Entity, &mut Vec<RowInfo>),
) -> Vec<RowInfo> {
    let mut rows = Vec::new();
    for groups in [headers, bodies, footers] {
        for rg in groups {
            let group_start = rows.len();
            append(rg, &mut rows);
            // Set group_end_row for all rows in this group.
            let group_end = rows.len();
            for row_info in &mut rows[group_start..group_end] {
                row_info.group_end_row = group_end;
            }
        }
    }

    // Add direct rows (including any anonymous row wrapping direct cells).
    // Direct rows are not in a row group, so group_end_row spans all remaining rows.
    let direct_start = rows.len();
    for &r in direct_rows {
        rows.push(RowInfo {
            entity: r,
            group: None,
            group_end_row: 0, // placeholder
        });
    }
    // Direct rows: group_end_row = total row count (set after all rows collected).
    let total = rows.len();
    for row_info in &mut rows[direct_start..total] {
        row_info.group_end_row = total;
    }

    rows
}

// ---------------------------------------------------------------------------
// Cell grid construction
// ---------------------------------------------------------------------------

/// Build the cell grid from collected rows.
///
/// Returns (cells, `num_cols`, `num_rows`).
///
/// Rows beyond [`MAX_TABLE_ROWS`] are silently truncated; column positions
/// beyond [`MAX_TABLE_COLS`] cause remaining cells in that row to be skipped.
///
/// `rowspan=0` is resolved to span the remaining rows in the cell's row group
/// (WHATWG §4.9.11), using the `group_end_row` from each `RowInfo`.
#[must_use]
pub(crate) fn build_cell_grid(dom: &EcsDom, rows: &[RowInfo]) -> (Vec<CellInfo>, usize, usize) {
    let mut cells = Vec::new();
    let mut num_rows = rows.len().min(MAX_TABLE_ROWS);
    // Budget check: limit rows so occupancy grid stays within memory budget.
    // Worst case each row could have MAX_TABLE_COLS columns of bool.
    if num_rows.saturating_mul(MAX_TABLE_COLS) > MAX_OCCUPANCY_CELLS {
        num_rows = MAX_OCCUPANCY_CELLS / MAX_TABLE_COLS;
    }
    if num_rows == 0 {
        return (cells, 0, 0);
    }

    // Occupancy grid: tracks which (row, col) positions are occupied by spanning cells.
    // Rows are pre-allocated; columns expand via `resize()`.
    let mut occupancy: Vec<Vec<bool>> = vec![Vec::new(); num_rows];
    let mut max_col = 0_usize;

    for (r, row_info) in rows.iter().enumerate().take(num_rows) {
        let row_children = dom.composed_children(row_info.entity);
        let mut col = 0_usize;

        for &child in &row_children {
            let child_style = elidex_layout_block::get_style(dom, child);
            // After fixup every box in a row is a cell; what is left has no box.
            if child_style.display != Display::TableCell {
                continue;
            }
            // Absolutely positioned table children are removed from table layout.
            if elidex_layout_block::positioned::is_absolutely_positioned(&child_style) {
                continue;
            }

            // Read colspan/rowspan from HTML attributes.
            let (colspan, rowspan) = read_span_attributes(dom, child);

            // Find next unoccupied column.
            while col < occupancy[r].len() && occupancy[r][col] {
                col += 1;
            }

            // Cap column position to avoid unbounded growth.
            if col >= MAX_TABLE_COLS {
                break;
            }

            // Clamp colspan so it doesn't push past the column limit.
            let max_span = MAX_TABLE_COLS - col; // safe: col < MAX_TABLE_COLS
            let clamped_colspan = (colspan as usize).min(max_span);
            let span_end_col = col + clamped_colspan; // safe: <= MAX_TABLE_COLS

            // Resolve rowspan: 0 means "span remaining rows in the row group"
            // (WHATWG §4.9.11), not the entire table.
            let resolved_rowspan = if rowspan == 0 {
                (row_info.group_end_row.min(num_rows) - r).max(1)
            } else {
                (rowspan as usize).min(num_rows - r)
            };
            let span_end_row = r + resolved_rowspan; // safe: <= num_rows

            // Mark occupancy for this cell's span.
            for occ_row in &mut occupancy[r..span_end_row] {
                if occ_row.len() < span_end_col {
                    occ_row.resize(span_end_col, false);
                }
                for slot in &mut occ_row[col..span_end_col] {
                    *slot = true;
                }
            }

            #[allow(clippy::cast_possible_truncation)] // clamped values fit in u32
            cells.push(CellInfo {
                entity: child,
                col,
                row: r,
                colspan: clamped_colspan as u32,
                rowspan: resolved_rowspan as u32,
            });

            max_col = max_col.max(span_end_col);
            col = span_end_col;
        }
    }

    (cells, max_col.min(MAX_TABLE_COLS), num_rows)
}

/// Read colspan and rowspan attributes from an entity.
///
/// Per WHATWG §4.9.11: colspan is clamped to `[1, 1000]`, rowspan to `[0, 65534]`.
/// `rowspan=0` is preserved as 0 (sentinel for "span remaining rows in group"),
/// resolved by `build_cell_grid()`.
#[must_use]
fn read_span_attributes(dom: &EcsDom, entity: Entity) -> (u32, u32) {
    const MAX_COLSPAN: u32 = 1000;
    const MAX_ROWSPAN: u32 = 65534;

    let (mut colspan, mut rowspan) = (1u32, 1u32);
    if let Ok(attrs) = dom.world().get::<&Attributes>(entity) {
        if let Some(val) = attrs
            .get("colspan")
            .and_then(elidex_plugin::DomString::as_scalar)
        {
            if let Ok(n) = val.parse::<u32>() {
                if n >= 1 {
                    colspan = n.min(MAX_COLSPAN);
                }
            }
        }
        if let Some(val) = attrs
            .get("rowspan")
            .and_then(elidex_plugin::DomString::as_scalar)
        {
            if let Ok(n) = val.parse::<u32>() {
                // rowspan=0 means "span remaining rows in the row group".
                // We keep 0 as a sentinel; build_cell_grid() resolves it.
                rowspan = n.min(MAX_ROWSPAN);
            }
        }
    }
    (colspan, rowspan)
}

// ---------------------------------------------------------------------------
// Row info for rowspan=0 resolution
// ---------------------------------------------------------------------------

/// Row metadata including row-group boundary information.
pub(crate) struct RowInfo {
    pub(crate) entity: Entity,
    /// The row group it was collected from.
    pub(crate) group: Option<Entity>,
    /// The exclusive end row index of the row group this row belongs to.
    /// For direct rows (not in a row group), this is the total row count.
    pub(crate) group_end_row: usize,
}

// ---------------------------------------------------------------------------
// Cell width calculation
// ---------------------------------------------------------------------------

/// Calculate the available width for a cell (sum of spanned columns + inter-column spacing).
#[must_use]
#[allow(clippy::cast_precision_loss)] // span counts are small integers
pub(crate) fn cell_available_width(
    col_widths: &[f32],
    cell: &CellInfo,
    spacing_h: f32,
    num_cols: usize,
) -> f32 {
    let w: f32 = col_widths[cell.col..span_end_col(cell, num_cols)]
        .iter()
        .sum();
    // Add spacing between spanned columns.
    let extra_spacing = spacing_h * (cell.colspan as f32 - 1.0).max(0.0);
    w + extra_spacing
}
