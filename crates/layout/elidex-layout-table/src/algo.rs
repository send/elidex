//! Table layout sizing algorithms and border-collapse logic.
//!
//! Implements CSS 2.1 §17.5 (table-layout: auto and fixed) and
//! §17.6 (border-collapse: collapse).

use elidex_layout_block::IntrinsicSizes;
use elidex_plugin::{BorderStyle, ComputedStyle};

use crate::{span_end_col, span_end_row, CellInfo, ColGroupBorderInfo, RowGroupInfo};

/// Maximum cells in the collapsed border grid (~8 MB budget).
/// Tables exceeding this threshold fall back to separate borders.
const MAX_COLLAPSE_GRID_CELLS: usize = 1_000_000;

/// Sanitize a float for layout: replace non-finite or negative values with 0.0.
#[inline]
fn sanitize_f32(v: f32) -> f32 {
    if v.is_finite() && v >= 0.0 {
        v
    } else {
        0.0
    }
}

// ---------------------------------------------------------------------------
// table-layout: auto (CSS 2.1 §17.5.2.2)
// ---------------------------------------------------------------------------

/// The width that a `<col>`, a `<colgroup>` or a cell specifies for a column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ColumnWidth {
    #[default]
    Auto,
    Length(f32),
    /// A percentage, resolved; zero is none.
    Percentage(f32),
}

impl ColumnWidth {
    fn px(self) -> f32 {
        match self {
            Self::Auto => 0.0,
            Self::Length(px) | Self::Percentage(px) => px,
        }
    }

    /// The width if it is a length, or zero.
    pub(crate) fn length(self) -> f32 {
        match self {
            Self::Length(px) => px,
            Self::Auto | Self::Percentage(_) => 0.0,
        }
    }

    /// The width as `table-layout: fixed` reads it: a width of zero is none.
    pub(crate) fn specified(self) -> Self {
        if self.px() > 0.0 {
            self
        } else {
            Self::Auto
        }
    }

    /// The same kind of width with `f` of it.
    pub(crate) fn map(self, f: impl FnOnce(f32) -> f32) -> Self {
        match self {
            Self::Auto => Self::Auto,
            Self::Length(px) => Self::Length(f(px)),
            Self::Percentage(px) => Self::Percentage(f(px)),
        }
    }
}

/// The terms of a cell's outer sizes on the inline axis of its table (CSS Tables 3 §3.8.2). A
/// length is one of the content box, whatever `box-sizing` is; `edges` are padding and border.
#[derive(Clone, Copy, Debug)]
pub struct CellSizes {
    pub content: IntrinsicSizes,
    pub min_width: f32,
    pub width: ColumnWidth,
    /// Infinite where it is no length.
    pub max_width: f32,
    pub edges: f32,
}

/// The measures of a column (CSS Tables 3 §3.8.3), from which it has its sizing type (§3.9.3).
#[derive(Clone, Copy, Debug, Default)]
pub struct Column {
    pub min: f32,
    pub max: f32,
    /// The intrinsic percentage width, resolved.
    pub(crate) percentage: f32,
    /// The outer min-content width of its `<col>` and `<colgroup>` (§3.8.2), or zero. Their outer
    /// max-content width, "max(min-width, min(max-width, width))", is never more.
    pub(crate) length: f32,
    /// The width that `table-layout: fixed` reads from them.
    pub(crate) fixed: ColumnWidth,
    /// §3.8.3: it "has a computed width that is not "auto", and is not a percentage".
    pub(crate) constrained: bool,
    /// Whether a cell starts in it.
    originates: bool,
}

impl Column {
    fn is_auto(&self) -> bool {
        self.percentage == 0.0 && !self.constrained
    }

    /// Whether it is a "pixel-column" (§3.9.3).
    fn is_pixel(&self) -> bool {
        self.percentage == 0.0 && self.constrained
    }
}

/// The measures of each column: the largest of its cells, whose sizes are `sizes`, and of what
/// `col_widths` has of it (CSS Tables 3 §3.8.3). `available` is 100% of the percentages.
///
/// A spanning cell is shared in proportion to the columns as they stand when it comes, not by
/// the steps of §3.8.3 for "cells of span up to N".
#[must_use]
pub fn column_measures(
    num_cols: usize,
    cells: &[CellInfo],
    sizes: &[CellSizes],
    col_widths: &[Column],
    available: f32,
) -> Vec<Column> {
    let mut columns = col_widths.to_vec();
    columns.resize(num_cols, Column::default());
    for (cell, sizes) in cells.iter().zip(sizes) {
        let column = &mut columns[cell.col];
        column.originates = true;
        // §3.8.3: constrained by "any of the cells spanning only that column"; the percentage is
        // "the largest of the percentage contributions of each cell that spans the column whose
        // colSpan is 1, of its corresponding table-column" and column group. The percentage of a
        // spanning cell is ignored; §3.8.3 shares it among the columns without one.
        if cell.colspan == 1 {
            match sizes.width {
                ColumnWidth::Auto => {}
                ColumnWidth::Length(_) => column.constrained = true,
                ColumnWidth::Percentage(px) => column.percentage = column.percentage.max(px),
            }
        }
    }
    // §3.8.3: at most "100% minus the sum of the intrinsic percentage width of all prior columns".
    let mut left = available;
    for column in &mut columns {
        column.percentage = column.percentage.min(left);
        left -= column.percentage;
    }

    for (cell, sizes) in cells.iter().zip(sizes) {
        // §3.8.2: "max(min-width, min-content width)", and "max(min-width, width, min-content
        // width, min(max-width, max-content width))". A constrained column has "width" for the
        // "max-content width": its last term is never the largest.
        let constrained = cell.colspan == 1 && columns[cell.col].constrained;
        let limit = if constrained { 0.0 } else { sizes.max_width };
        let min = sizes.min_width.max(sizes.content.min_content);
        let content = limit.min(sizes.content.max_content);
        // The edges can make a finite size infinite.
        let max = sanitize_f32(min.max(sizes.width.length()).max(content) + sizes.edges);
        let min = sanitize_f32(min + sizes.edges);
        if cell.colspan == 1 {
            let column = &mut columns[cell.col];
            column.min = column.min.max(min);
            column.max = column.max.max(max);
        } else {
            let spanned = &mut columns[cell.col..span_end_col(cell, num_cols)];
            let weight = |column: &Column| column.max.max(column.min).max(1.0);
            let sum: f32 = spanned.iter().map(weight).sum();
            for column in spanned {
                let share = weight(column) / sum;
                column.min = column.min.max(min * share);
                column.max = column.max.max(max * share);
            }
        }
    }

    for column in &mut columns {
        column.min = column.min.max(column.length);
        // §3.9.3: every sizing-guess above the first gives a percent-column the larger of its
        // percentage and its min-content width.
        column.max = if column.percentage > 0.0 {
            column.min.max(column.percentage)
        } else {
            column.max.max(column.min)
        };
    }
    columns
}

/// The used widths of the columns in `available` (CSS Tables 3 §3.9.3), from their
/// [`column_measures`]: "the linear combination ... of the two consecutive sizing-guesses whose
/// width sums bound the available width", or more than the last guess ([`distribute_excess`]).
/// Below the first guess the columns overflow.
#[must_use]
pub fn auto_column_widths(
    num_cols: usize,
    cells: &[CellInfo],
    sizes: &[CellSizes],
    col_widths: &[Column],
    available: f32,
) -> Vec<f32> {
    let available = sanitize_f32(available);
    let columns = column_measures(num_cols, cells, sizes, col_widths, available);
    let min_content = |column: &Column| column.min;
    let min_content_percentage = |column: &Column| {
        if column.percentage > 0.0 {
            column.max
        } else {
            column.min
        }
    };
    let min_content_specified = |column: &Column| {
        if column.is_auto() {
            column.min
        } else {
            column.max
        }
    };
    let max_content = |column: &Column| column.max;
    let guesses: [&dyn Fn(&Column) -> f32; 4] = [
        &min_content,
        &min_content_percentage,
        &min_content_specified,
        &max_content,
    ];

    let mut below: Option<(Vec<f32>, f32)> = None;
    for guess in guesses {
        let widths: Vec<f32> = columns.iter().map(guess).collect();
        let sum: f32 = widths.iter().sum();
        // A fitted table has the sum of a guess up to rounding; a column gets its content then.
        if (sum - available).abs() < ROUNDING {
            return widths;
        }
        if sum > available {
            let Some((from, from_sum)) = below else {
                return widths;
            };
            let part = (available - from_sum) / (sum - from_sum);
            let mixed = from.iter().zip(&widths);
            return mixed.map(|(from, to)| from + (to - from) * part).collect();
        }
        below = Some((widths, sum));
    }
    distribute_excess(&columns, available)
}

/// The largest difference that sums of the same widths can have, in px.
const ROUNDING: f32 = 0.01;

/// The columns at their maxima, and the rest of `available` by the first of the rules in CSS
/// Tables 3 §3.9.3.2 that has columns "allowed to grow".
fn distribute_excess(columns: &[Column], available: f32) -> Vec<f32> {
    type Rule = (fn(&Column) -> bool, fn(&Column) -> f32);
    let rules: [Rule; 6] = [
        // 1. "non-constrained columns that have originating cells with intrinsic percentage
        // width of 0% and with nonzero max-content width", "in proportion to max-content width"
        (|c| c.is_auto() && c.originates && c.max > 0.0, |c| c.max),
        // 2. those without the last condition, "by equal amounts"
        (|c| c.is_auto() && c.originates, |_| 1.0),
        // 3. "constrained columns with intrinsic percentage width of 0% and with nonzero
        // max-content width", "in proportion to max-content width"
        (|c| c.is_pixel() && c.max > 0.0, |c| c.max),
        // 4. "columns with intrinsic percentage width greater than 0%", "in proportion to
        // intrinsic percentage width"
        (|c| c.percentage > 0.0, |c| c.percentage),
        // 5. "all columns that have originating cells", "by equal amounts"
        (|c| c.originates, |_| 1.0),
        // 6. "all columns", "by equal amounts"
        (|_| true, |_| 1.0),
    ];
    let Some((grows, share)) = rules
        .into_iter()
        .find(|(grows, _)| columns.iter().any(grows))
    else {
        return Vec::new();
    };
    let shares = |column: &Column| if grows(column) { share(column) } else { 0.0 };
    let total: f32 = columns.iter().map(shares).sum();
    let excess = available - columns.iter().map(|column| column.max).sum::<f32>();
    columns
        .iter()
        .map(|column| column.max + excess * (shares(column) / total))
        .collect()
}

// ---------------------------------------------------------------------------
// table-layout: fixed (CSS 2.1 §17.5.2.1)
// ---------------------------------------------------------------------------

/// Distribute available width among columns using the fixed table layout algorithm.
///
/// Per CSS 2.1 §17.5.2.1, `<col>`/`<colgroup>` widths are applied first
/// (highest priority), then first-row cell widths fill in any remaining columns.
/// Columns without an explicit width share the remaining space equally. Without such a column,
/// CSS Tables 3 §3.9.3.2 shares it among those with a length in proportion to it, or else among
/// those with a percentage.
#[must_use]
#[allow(clippy::cast_precision_loss)] // column/span counts are small integers
pub fn fixed_column_widths(
    num_cols: usize,
    first_row_cells: &[CellInfo],
    first_row_explicit_widths: &[ColumnWidth],
    col_element_widths: &[ColumnWidth],
    available: f32,
) -> Vec<f32> {
    if num_cols == 0 {
        return Vec::new();
    }

    let available = sanitize_f32(available);
    let mut widths = vec![ColumnWidth::Auto; num_cols];

    // Step 1: Apply <col>/<colgroup> widths (highest priority, CSS 2.1 §17.5.2.1).
    for (width, col) in widths.iter_mut().zip(col_element_widths) {
        *width = *col;
    }

    // Step 2: Apply first-row cell widths for columns not already set by col elements. A
    // spanning cell shares its width equally among its columns.
    for (cell, explicit) in first_row_cells.iter().zip(first_row_explicit_widths) {
        let per_col = explicit.map(|w| w / cell.colspan as f32);
        for width in &mut widths[cell.col..span_end_col(cell, num_cols)] {
            if *width == ColumnWidth::Auto {
                *width = per_col;
            }
        }
    }

    // CSS Tables 3 §3.9.3.1: percentages that do not fit beside the lengths fill what they leave.
    let lengths: f32 = widths.iter().map(|w| w.length()).sum();
    let percentages = widths.iter().map(|w| w.px()).sum::<f32>() - lengths;
    let fits = ((available - lengths).max(0.0) / percentages).min(1.0);
    for width in &mut widths {
        if let ColumnWidth::Percentage(px) = width {
            *px *= fits;
        }
    }

    // Share what is left over.
    let assigned: f32 = widths.iter().map(|w| w.px()).sum();
    let excess = (available - assigned).max(0.0);
    let auto_count = widths.iter().filter(|&&w| w == ColumnWidth::Auto).count();
    if auto_count > 0 {
        let each = excess / auto_count as f32;
        let used = |&w: &ColumnWidth| if w == ColumnWidth::Auto { each } else { w.px() };
        return widths.iter().map(used).collect();
    }
    let share = |w: ColumnWidth| if lengths > 0.0 { w.length() } else { w.px() };
    let total: f32 = widths.iter().map(|&w| share(w)).sum();
    // Collapsed borders can leave every width at zero.
    let part = |w| {
        if total > 0.0 {
            share(w) / total
        } else {
            1.0 / num_cols as f32
        }
    };
    widths.iter().map(|&w| w.px() + excess * part(w)).collect()
}

// ---------------------------------------------------------------------------
// border-collapse: collapse (CSS 2.1 §17.6)
// ---------------------------------------------------------------------------

/// Collapsed border widths for a single cell (4 sides).
#[derive(Clone, Debug, Default)]
pub struct CollapsedBorders {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// Priority order for border conflict resolution (CSS 2.1 §17.6.2.1).
///
/// Lower value = lower priority. Full spec priority:
/// cell > row > row-group > column > column-group > table.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum BorderOrigin {
    Table = 0,
    ColumnGroup = 1,
    Column = 2,
    RowGroup = 3,
    Row = 4,
    Cell = 5,
}

/// A candidate border for collapse resolution.
#[derive(Clone)]
struct BorderCandidate {
    width: f32,
    style: BorderStyle,
    origin: BorderOrigin,
}

impl BorderCandidate {
    /// Returns true if this border beats `other` in CSS 2.1 §17.6.2.1 conflict resolution.
    ///
    /// Priority: hidden always wins → none always loses → wider wins →
    /// style priority (double > solid > dashed > dotted > ridge > outset > groove > inset)
    /// → higher origin wins (cell > row > row-group > column > column-group > table).
    fn beats(&self, other: &Self) -> bool {
        // 1. `hidden` always wins.
        if self.style == BorderStyle::Hidden && other.style != BorderStyle::Hidden {
            return true;
        }
        if other.style == BorderStyle::Hidden && self.style != BorderStyle::Hidden {
            return false;
        }
        // 2. `none` always loses.
        if self.style == BorderStyle::None && other.style != BorderStyle::None {
            return false;
        }
        if other.style == BorderStyle::None && self.style != BorderStyle::None {
            return true;
        }
        // 3. Wider wins.
        if (self.width - other.width).abs() > f32::EPSILON {
            return self.width > other.width;
        }
        // 4. Equal width: style priority (CSS 2.1 §17.6.2.1).
        let sp_self = style_priority(self.style);
        let sp_other = style_priority(other.style);
        if sp_self != sp_other {
            return sp_self > sp_other;
        }
        // 5. Same style: higher origin wins (cell > row > row-group > table).
        self.origin > other.origin
    }
}

/// Border style priority for collapse resolution (CSS 2.1 §17.6.2.1).
fn style_priority(style: BorderStyle) -> u8 {
    match style {
        BorderStyle::Double => 8,
        BorderStyle::Solid => 7,
        BorderStyle::Dashed => 6,
        BorderStyle::Dotted => 5,
        BorderStyle::Ridge => 4,
        BorderStyle::Outset => 3,
        BorderStyle::Groove => 2,
        BorderStyle::Inset => 1,
        BorderStyle::Hidden | BorderStyle::None => 0,
    }
}

/// Check if a column border candidate beats `best` and update if so.
fn check_col_border(
    best: &mut BorderCandidate,
    col_styles: &[Option<ComputedStyle>],
    col: usize,
    side: fn(&ComputedStyle) -> (f32, BorderStyle),
) {
    if let Some(Some(cs)) = col_styles.get(col) {
        let (w, s) = side(cs);
        let cand = BorderCandidate {
            width: w,
            style: s,
            origin: BorderOrigin::Column,
        };
        if cand.beats(best) {
            *best = cand;
        }
    }
}

/// Check if a colgroup border candidate beats `best` and update if so.
fn check_colgroup_border(
    best: &mut BorderCandidate,
    col_group_infos: &[ColGroupBorderInfo],
    col_to_group: &[Option<usize>],
    col: usize,
    boundary_col: usize,
    is_start: bool,
    side: fn(&ComputedStyle) -> (f32, BorderStyle),
) {
    if let Some(gi) = col_to_group.get(col).copied().flatten() {
        let cg = &col_group_infos[gi];
        let at_boundary = if is_start {
            boundary_col == cg.start_col
        } else {
            boundary_col == cg.end_col
        };
        if at_boundary {
            let (w, s) = side(&cg.style);
            let cand = BorderCandidate {
                width: w,
                style: s,
                origin: BorderOrigin::ColumnGroup,
            };
            if cand.beats(best) {
                *best = cand;
            }
        }
    }
}

/// Resolve collapsed borders for all cells in the table.
///
/// Returns a vector parallel to `cells` with the resolved border widths for each cell.
/// Includes row, row-group, column, and column-group borders in the conflict resolution
/// chain (CSS 2.1 §17.6.2.1: cell > row > row-group > column > column-group > table).
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    clippy::too_many_arguments
)]
pub fn resolve_collapsed_borders(
    cells: &[CellInfo],
    cell_styles: &[ComputedStyle],
    table_style: &ComputedStyle,
    row_styles: &[ComputedStyle],
    row_group_infos: &[RowGroupInfo],
    col_styles: &[Option<ComputedStyle>],
    col_group_infos: &[ColGroupBorderInfo],
    num_cols: usize,
    num_rows: usize,
) -> Vec<CollapsedBorders> {
    let make_border = |style: &ComputedStyle,
                       side: fn(&ComputedStyle) -> (f32, BorderStyle),
                       origin: BorderOrigin|
     -> BorderCandidate {
        let (w, s) = side(style);
        BorderCandidate {
            width: w,
            style: s,
            origin,
        }
    };

    // Budget check: fall back to default borders for very large tables
    // to avoid excessive memory allocation (grid would be rows × cols × 8 bytes).
    if num_rows.saturating_mul(num_cols) > MAX_COLLAPSE_GRID_CELLS {
        return vec![CollapsedBorders::default(); cells.len()];
    }

    // Build a grid lookup: (row, col) → cell index.
    let mut grid: Vec<Vec<Option<usize>>> = vec![vec![None; num_cols]; num_rows];
    for (i, cell) in cells.iter().enumerate() {
        for grid_row in &mut grid[cell.row..span_end_row(cell, num_rows)] {
            for slot in &mut grid_row[cell.col..span_end_col(cell, num_cols)] {
                *slot = Some(i);
            }
        }
    }

    // Build row → row-group index lookup.
    let mut row_to_group: Vec<Option<usize>> = vec![None; num_rows];
    for (gi, rg) in row_group_infos.iter().enumerate() {
        for slot in &mut row_to_group[rg.start_row..rg.end_row.min(num_rows)] {
            *slot = Some(gi);
        }
    }

    // Build col → col-group index lookup.
    let mut col_to_group: Vec<Option<usize>> = vec![None; num_cols];
    for (gi, cg) in col_group_infos.iter().enumerate() {
        for slot in &mut col_to_group[cg.start_col..cg.end_col.min(num_cols)] {
            *slot = Some(gi);
        }
    }

    let mut result = vec![CollapsedBorders::default(); cells.len()];

    for (i, cell) in cells.iter().enumerate() {
        let style = &cell_styles[i];
        let this_top = make_border(style, border_top, BorderOrigin::Cell);
        let this_right = make_border(style, border_right, BorderOrigin::Cell);
        let this_bottom = make_border(style, border_bottom, BorderOrigin::Cell);
        let this_left = make_border(style, border_left, BorderOrigin::Cell);

        let col_end = span_end_col(cell, num_cols);
        let row_end = span_end_row(cell, num_rows);

        // --- Top edge ---
        {
            let mut best = this_top.clone();

            // Row border (top of this cell's row).
            if cell.row < row_styles.len() {
                let row_b = make_border(&row_styles[cell.row], border_top, BorderOrigin::Row);
                if row_b.beats(&best) {
                    best = row_b;
                }
            }

            // Row-group border (top, if cell is in the first row of the group).
            if let Some(gi) = row_to_group.get(cell.row).copied().flatten() {
                if cell.row == row_group_infos[gi].start_row {
                    let rg_b = make_border(
                        &row_group_infos[gi].style,
                        border_top,
                        BorderOrigin::RowGroup,
                    );
                    if rg_b.beats(&best) {
                        best = rg_b;
                    }
                }
            }

            // Column/colgroup top borders only at table top edge.
            if cell.row == 0 {
                for c in cell.col..col_end {
                    check_col_border(&mut best, col_styles, c, border_top);
                    check_colgroup_border(
                        &mut best,
                        col_group_infos,
                        &col_to_group,
                        c,
                        c,
                        true,
                        border_top,
                    );
                }
            }

            if cell.row == 0 {
                // Table border.
                let tb = make_border(table_style, border_top, BorderOrigin::Table);
                if tb.beats(&best) {
                    best = tb;
                }
            } else {
                // Neighbor cell bottom borders.
                let neighbor_row = &grid[cell.row - 1];
                for slot in &neighbor_row[cell.col..col_end] {
                    if let Some(ni) = *slot {
                        let cand = make_border(&cell_styles[ni], border_bottom, BorderOrigin::Cell);
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
                // Neighbor row bottom border.
                if cell.row - 1 < row_styles.len() {
                    let cand =
                        make_border(&row_styles[cell.row - 1], border_bottom, BorderOrigin::Row);
                    if cand.beats(&best) {
                        best = cand;
                    }
                }
                // Neighbor rowgroup bottom border (R-1: internal boundary).
                if let Some(gi) = row_to_group.get(cell.row - 1).copied().flatten() {
                    if cell.row == row_group_infos[gi].end_row {
                        let cand = make_border(
                            &row_group_infos[gi].style,
                            border_bottom,
                            BorderOrigin::RowGroup,
                        );
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
            }
            result[i].top = best.width;
        }

        // --- Bottom edge ---
        {
            let bottom_row = row_end.saturating_sub(1);
            let mut best = this_bottom.clone();

            // Row border (bottom of last spanned row).
            if bottom_row < row_styles.len() {
                let row_b = make_border(&row_styles[bottom_row], border_bottom, BorderOrigin::Row);
                if row_b.beats(&best) {
                    best = row_b;
                }
            }

            // Row-group border (bottom, if cell's last row is the last in the group).
            if let Some(gi) = row_to_group.get(bottom_row).copied().flatten() {
                if bottom_row + 1 == row_group_infos[gi].end_row {
                    let rg_b = make_border(
                        &row_group_infos[gi].style,
                        border_bottom,
                        BorderOrigin::RowGroup,
                    );
                    if rg_b.beats(&best) {
                        best = rg_b;
                    }
                }
            }

            // Column/colgroup bottom borders only at table bottom edge.
            if bottom_row + 1 >= num_rows {
                for c in cell.col..col_end {
                    check_col_border(&mut best, col_styles, c, border_bottom);
                    check_colgroup_border(
                        &mut best,
                        col_group_infos,
                        &col_to_group,
                        c,
                        c + 1,
                        false,
                        border_bottom,
                    );
                }
            }

            if bottom_row + 1 >= num_rows {
                let tb = make_border(table_style, border_bottom, BorderOrigin::Table);
                if tb.beats(&best) {
                    best = tb;
                }
            } else {
                let neighbor_row = &grid[bottom_row + 1];
                for slot in &neighbor_row[cell.col..col_end] {
                    if let Some(ni) = *slot {
                        let cand = make_border(&cell_styles[ni], border_top, BorderOrigin::Cell);
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
                if bottom_row + 1 < row_styles.len() {
                    let cand =
                        make_border(&row_styles[bottom_row + 1], border_top, BorderOrigin::Row);
                    if cand.beats(&best) {
                        best = cand;
                    }
                }
                // Neighbor rowgroup top border (R-1: internal boundary).
                if let Some(gi) = row_to_group.get(bottom_row + 1).copied().flatten() {
                    if bottom_row + 1 == row_group_infos[gi].start_row {
                        let cand = make_border(
                            &row_group_infos[gi].style,
                            border_top,
                            BorderOrigin::RowGroup,
                        );
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
            }
            result[i].bottom = best.width;
        }

        // --- Left edge ---
        {
            let mut best = this_left.clone();

            // Row/row-group borders for ALL spanned rows (F-5 fix: was only cell.row).
            for r in cell.row..row_end {
                if r < row_styles.len() {
                    let row_b = make_border(&row_styles[r], border_left, BorderOrigin::Row);
                    if row_b.beats(&best) {
                        best = row_b;
                    }
                }
                if let Some(gi) = row_to_group.get(r).copied().flatten() {
                    let rg_b = make_border(
                        &row_group_infos[gi].style,
                        border_left,
                        BorderOrigin::RowGroup,
                    );
                    if rg_b.beats(&best) {
                        best = rg_b;
                    }
                }
            }

            // Column border (left of this cell's first column).
            check_col_border(&mut best, col_styles, cell.col, border_left);
            // Colgroup border (left, if cell.col is at group start).
            check_colgroup_border(
                &mut best,
                col_group_infos,
                &col_to_group,
                cell.col,
                cell.col,
                true,
                border_left,
            );

            if cell.col == 0 {
                let tb = make_border(table_style, border_left, BorderOrigin::Table);
                if tb.beats(&best) {
                    best = tb;
                }
            } else {
                let left_col = cell.col - 1;
                for grid_row in &grid[cell.row..row_end] {
                    if let Some(ni) = grid_row[left_col] {
                        let cand = make_border(&cell_styles[ni], border_right, BorderOrigin::Cell);
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
                // Neighbor column's right border.
                if let Some(Some(cs)) = col_styles.get(left_col) {
                    let cand = make_border(cs, border_right, BorderOrigin::Column);
                    if cand.beats(&best) {
                        best = cand;
                    }
                }
                // Neighbor colgroup's right border (if left_col is at group end).
                if let Some(gi) = col_to_group.get(left_col).copied().flatten() {
                    if left_col + 1 == col_group_infos[gi].end_col {
                        let cand = make_border(
                            &col_group_infos[gi].style,
                            border_right,
                            BorderOrigin::ColumnGroup,
                        );
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
            }
            result[i].left = best.width;
        }

        // --- Right edge ---
        {
            let right_col = col_end.saturating_sub(1);
            let mut best = this_right.clone();

            // Row/row-group borders for ALL spanned rows (F-5 fix: was only cell.row).
            for r in cell.row..row_end {
                if r < row_styles.len() {
                    let row_b = make_border(&row_styles[r], border_right, BorderOrigin::Row);
                    if row_b.beats(&best) {
                        best = row_b;
                    }
                }
                if let Some(gi) = row_to_group.get(r).copied().flatten() {
                    let rg_b = make_border(
                        &row_group_infos[gi].style,
                        border_right,
                        BorderOrigin::RowGroup,
                    );
                    if rg_b.beats(&best) {
                        best = rg_b;
                    }
                }
            }

            // Column border (right of this cell's last column).
            check_col_border(&mut best, col_styles, right_col, border_right);
            // Colgroup border (right, if col_end is at group end).
            check_colgroup_border(
                &mut best,
                col_group_infos,
                &col_to_group,
                right_col,
                col_end,
                false,
                border_right,
            );

            if right_col + 1 >= num_cols {
                let tb = make_border(table_style, border_right, BorderOrigin::Table);
                if tb.beats(&best) {
                    best = tb;
                }
            } else {
                let check_col = right_col + 1;
                for grid_row in &grid[cell.row..row_end] {
                    if let Some(ni) = grid_row[check_col] {
                        let cand = make_border(&cell_styles[ni], border_left, BorderOrigin::Cell);
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
                // Neighbor column's left border.
                if let Some(Some(cs)) = col_styles.get(check_col) {
                    let cand = make_border(cs, border_left, BorderOrigin::Column);
                    if cand.beats(&best) {
                        best = cand;
                    }
                }
                // Neighbor colgroup's left border (if check_col is at group start).
                if let Some(gi) = col_to_group.get(check_col).copied().flatten() {
                    if check_col == col_group_infos[gi].start_col {
                        let cand = make_border(
                            &col_group_infos[gi].style,
                            border_left,
                            BorderOrigin::ColumnGroup,
                        );
                        if cand.beats(&best) {
                            best = cand;
                        }
                    }
                }
            }
            result[i].right = best.width;
        }
    }

    result
}

/// Extract (width, style) for the top border from a computed style.
fn border_top(s: &ComputedStyle) -> (f32, BorderStyle) {
    (s.border_top.width, s.border_top.style)
}

/// Extract (width, style) for the right border from a computed style.
fn border_right(s: &ComputedStyle) -> (f32, BorderStyle) {
    (s.border_right.width, s.border_right.style)
}

/// Extract (width, style) for the bottom border from a computed style.
fn border_bottom(s: &ComputedStyle) -> (f32, BorderStyle) {
    (s.border_bottom.width, s.border_bottom.style)
}

/// Extract (width, style) for the left border from a computed style.
fn border_left(s: &ComputedStyle) -> (f32, BorderStyle) {
    (s.border_left.width, s.border_left.style)
}
