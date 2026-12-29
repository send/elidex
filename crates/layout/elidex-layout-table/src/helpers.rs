//! Helper functions for table layout (extracted from `lib.rs`).
//!
//! Contains column width computation, cell positioning helpers,
//! and the `TableColumnInput` parameter struct.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_layout_block::intrinsic::{cell_content_sizes, Stated};
use elidex_layout_block::{
    inline_pb, sanitize_border, sanitize_padding, FormattingDispatch, ItemContext, LayoutEnv,
    LayoutInput, PercentageBasis, UsedAssignment,
};
use elidex_plugin::{
    BorderCollapse, BoxSizing, ComputedStyle, CssSize, Dimension, Display, EdgeSizes, LayoutBox,
    Point, Rect, TableLayout, WritingModeContext,
};

use crate::algo::{
    auto_column_widths, fixed_column_widths, CellSizes, CollapsedBorders, Column, ColumnWidth,
};
use crate::grid::CellInfo;
use crate::ColGroupBorderInfo;

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

/// Lay out a caption at `offset` in the wrapper box of its table, whose flow is `flow` and
/// whose inline extent is `wrapper_inline` (CSS 2 §17.4). Returns the extent of the caption's
/// margin box along the wrapper's block axis.
pub(crate) fn layout_caption(
    dom: &mut EcsDom,
    caption: Entity,
    input: &LayoutInput<'_>,
    flow: WritingModeContext,
    wrapper_inline: f32,
    offset: Point,
    dispatch: FormattingDispatch,
) -> f32 {
    let horizontal = flow.is_horizontal();
    let (width, height) = if horizontal {
        (Some(wrapper_inline), None)
    } else {
        (None, Some(wrapper_inline))
    };
    let caption_input = LayoutInput {
        available_height_if_indefinite: None,
        basis: PercentageBasis::new(width, height, flow),
        item_context: ItemContext::NormalFlow,
        assigned: UsedAssignment::default(),
        containing: CssSize {
            width: width.unwrap_or(input.containing.width),
            height,
        },
        offset,
        depth: input.depth + 1,
        float_ctx: None,
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        ..*input
    };
    let lb = dispatch.layout(dom, caption, &caption_input).layout_box;
    let outer = lb.margin_box().size;
    dom.put_output(caption, lb, input.placement());
    if horizontal {
        outer.height
    } else {
        outer.width
    }
}

/// Build the final `LayoutBox` for the table element.
#[must_use]
pub(crate) fn build_table_layout_box(
    padding: &EdgeSizes,
    border: &EdgeSizes,
    margin: &EdgeSizes,
    content_origin: Point,
    content_width: f32,
    content_height: f32,
    first_baseline: Option<f32>,
) -> LayoutBox {
    LayoutBox {
        content: Rect::new(
            content_origin.x,
            content_origin.y,
            content_width,
            content_height,
        ),
        padding: *padding,
        border: *border,
        margin: *margin,
        first_baseline,
        layout_generation: 0,
    }
}

// ---------------------------------------------------------------------------
// Column width helpers
// ---------------------------------------------------------------------------

/// Collect per-column widths, styles, and column-group ranges in a single walk.
///
/// Combines width resolution and border-style collection for `<col>`/`<colgroup>`
/// elements (CSS 2.1 §17.5.2.1 + §17.6.2.1).
///
/// `available_for_cols` is what a percentage width resolves against; without it, a percentage
/// width is none.
///
/// Returns `(col_widths, col_styles, col_group_infos)` where:
/// - `col_widths[c]` is what the `<col>` and `<colgroup>` covering column `c` give it
/// - `col_styles[c]` is the `ComputedStyle` of the `<col>` covering column `c` (if any)
/// - `col_group_infos` records each `<colgroup>` range and style
#[must_use]
pub(crate) fn collect_col_info(
    dom: &EcsDom,
    children: &[Entity],
    num_cols: usize,
    available_for_cols: Option<f32>,
) -> (
    Vec<Column>,
    Vec<Option<ComputedStyle>>,
    Vec<ColGroupBorderInfo>,
) {
    let mut widths = vec![Column::default(); num_cols];
    let mut styles: Vec<Option<ComputedStyle>> = vec![None; num_cols];
    let mut col_groups: Vec<ColGroupBorderInfo> = Vec::new();
    let mut col_idx = 0;

    for &child in children {
        if col_idx >= num_cols {
            break;
        }
        let child_style = elidex_layout_block::get_style(dom, child);
        match child_style.display {
            Display::TableColumnGroup => {
                let group_start = col_idx;
                let group = resolve_col_width(&child_style, Column::default(), available_for_cols);
                // CSS Display 3 §2.5 and CSS Shadow 1 §4.1 apply inside a column group too.
                for cc in elidex_layout_block::composed_children_flat(dom, child) {
                    if col_idx >= num_cols {
                        break;
                    }
                    let cc_style = elidex_layout_block::get_style(dom, cc);
                    if cc_style.display == Display::TableColumn {
                        let span = col_span_count(dom, cc);
                        let w = resolve_col_width(&cc_style, group, available_for_cols);
                        for _ in 0..span {
                            if col_idx < num_cols {
                                widths[col_idx] = w;
                                styles[col_idx] = Some(cc_style.clone());
                                col_idx += 1;
                            }
                        }
                    }
                }
                // If the colgroup has no col children, apply its span attribute.
                if col_idx == group_start {
                    let span = col_span_count(dom, child);
                    for _ in 0..span {
                        if col_idx < num_cols {
                            widths[col_idx] = group;
                            col_idx += 1;
                        }
                    }
                }
                col_groups.push(ColGroupBorderInfo {
                    style: child_style,
                    start_col: group_start,
                    end_col: col_idx,
                });
            }
            Display::TableColumn => {
                let span = col_span_count(dom, child);
                let w = resolve_col_width(&child_style, Column::default(), available_for_cols);
                for _ in 0..span {
                    if col_idx < num_cols {
                        widths[col_idx] = w;
                        styles[col_idx] = Some(child_style.clone());
                        col_idx += 1;
                    }
                }
            }
            _ => {}
        }
    }
    (widths, styles, col_groups)
}

/// `column`, which has what its group gives, with the larger of the sizes and of the percentages
/// (CSS Tables 3 §3.8.3). Fixed layout has the width of the group where `style` has none.
fn resolve_col_width(style: &ComputedStyle, mut column: Column, available: Option<f32>) -> Column {
    let width = limited_width(&style.width, &style.max_width, available);
    let min = resolve_width(&style.min_width, available).length();
    column.length = column.length.max(min).max(width.length());
    match width {
        ColumnWidth::Auto => {}
        ColumnWidth::Length(_) => column.constrained = true,
        ColumnWidth::Percentage(px) => column.percentage = column.percentage.max(px),
    }
    let fixed = resolve_width(&style.width, available).specified();
    if fixed != ColumnWidth::Auto {
        column.fixed = fixed;
    }
    column
}

/// `width`, a percentage at most `max` (CSS Tables 3 §3.8.2, "percentage contributions").
fn limited_width(width: &Dimension, max: &Dimension, available: Option<f32>) -> ColumnWidth {
    let width = resolve_width(width, available);
    match (width, resolve_width(max, available)) {
        (ColumnWidth::Percentage(px), ColumnWidth::Percentage(max)) => {
            ColumnWidth::Percentage(px.min(max))
        }
        _ => width,
    }
}

/// `width` of a column, column group or cell, a percentage resolved against `available`.
fn resolve_width(width: &Dimension, available: Option<f32>) -> ColumnWidth {
    // CSS Values 4 §10.11 applies to columns, column groups and cells.
    if width.is_mixed() {
        return ColumnWidth::Auto;
    }
    match width.used_value(available).filter(|px| px.is_finite()) {
        Some(px) if !width.depends_on_percentage() => ColumnWidth::Length(px.max(0.0)),
        Some(px) => ColumnWidth::Percentage(px.max(0.0)),
        _ => ColumnWidth::Auto,
    }
}

/// The spacing between the columns of a table and around them (CSS 2 §17.6.1), for its layout
/// and its measure. In a vertical table it is the wrong value of the two
/// (`#11-vertical-table-physical-axes`).
pub(crate) fn column_spacing(style: &ComputedStyle) -> f32 {
    match style.border_collapse {
        BorderCollapse::Collapse => 0.0,
        BorderCollapse::Separate => style.border_spacing_h,
    }
}

/// The sizes of each cell on the inline axis of the table, whose flow is `flow`, as
/// the columns read them (CSS Tables 3 §3.8.2), but no percentages ([`compute_column_widths`]).
/// `env` is that of the table. In fixed mode ([`is_fixed`]) "the content of its table-cells is
/// ignored" (§3.5.1): there are none.
pub(crate) fn cell_sizes(
    dom: &mut EcsDom,
    fixed_mode: bool,
    cells: &[CellInfo],
    flow: WritingModeContext,
    env: &LayoutEnv<'_>,
) -> Vec<CellSizes> {
    if fixed_mode {
        return Vec::new();
    }
    let env = env.deeper_for_cells();
    let mut sizes = Vec::with_capacity(cells.len());
    for cell in cells {
        let (content, own) = cell_content_sizes(dom, cell.entity, flow, &env);
        sizes.push(CellSizes {
            content,
            min_width: own.min,
            width: match own.preferred {
                Stated::Length(px) => ColumnWidth::Length(px),
                Stated::Auto | Stated::Cyclic(_) => ColumnWidth::Auto,
            },
            max_width: own.maximum().unwrap_or(f32::INFINITY),
            edges: own.edges,
        });
    }
    sizes
}

/// Get the `span` count for a `<col>` element from its HTML `span` attribute.
///
/// Defaults to 1 if the attribute is absent or invalid. Clamped to 1000 max
/// to prevent degenerate tables (WHATWG §4.9.11).
pub(crate) fn col_span_count(dom: &EcsDom, entity: Entity) -> usize {
    let Ok(attrs) = dom.world().get::<&Attributes>(entity) else {
        return 1;
    };
    attrs
        .get("span")
        .and_then(|val| val.as_scalar()?.parse::<u32>().ok())
        .filter(|&n| n >= 1)
        .map_or(1, |n| n.min(1000) as usize)
}

// ---------------------------------------------------------------------------
// Column width computation
// ---------------------------------------------------------------------------

/// Parameters for column width computation.
pub(crate) struct TableColumnInput<'a> {
    /// Whether the table is in fixed mode ([`is_fixed`]).
    pub(crate) fixed_mode: bool,
    /// The flow the table has as its cells' containing block.
    pub(crate) cell_flow: elidex_plugin::WritingModeContext,
    pub(crate) cells: &'a [CellInfo],
    pub(crate) cell_styles: &'a [ComputedStyle],
    pub(crate) collapsed_borders: &'a [CollapsedBorders],
    /// Per-column widths from `<col>`/`<colgroup>` elements (CSS 2.1 §17.5.2.1).
    pub(crate) col_element_widths: &'a [Column],
    pub(crate) num_cols: usize,
    pub(crate) available_for_cols: f32,
    pub(crate) is_collapse: bool,
}

/// The size that `style` states on the inline axis of `flow`, and its maximum. "width" in CSS
/// Tables 3 is that size.
fn inline_width(style: &ComputedStyle, flow: WritingModeContext) -> (&Dimension, &Dimension) {
    if flow.is_horizontal() {
        (&style.width, &style.max_width)
    } else {
        (&style.height, &style.max_height)
    }
}

/// Whether a table is "laid out in fixed mode": its width is not `auto` (CSS Tables 3 §3.5.1).
/// `flow` is the flow of its cells. `resolves`: whether a percentage has something to resolve
/// against. The measure has not: a contribution "is calculated as if its width were auto" (CSS
/// Sizing 3 §5.2.1). §3.5.1 leaves out `max-content` too, which [`Dimension`] does not have.
pub(crate) fn is_fixed(style: &ComputedStyle, flow: WritingModeContext, resolves: bool) -> bool {
    let (width, _) = inline_width(style, flow);
    let auto = width.is_auto() || (!resolves && width.depends_on_percentage());
    style.table_layout == TableLayout::Fixed && !auto
}

/// The outer width that a cell of the first row specifies for a fixed table (CSS Tables 3 §3.8.3).
/// `box-sizing` puts the padding and border around a length or in it; percentages of padding count
/// as 0 (`#11-cell-percentage-padding-not-in-column-widths`). A percentage ignores both (§3.9.3.1),
/// and with `collapse` a length does, a gap (`#11-collapsed-border-half-used-inconsistently`).
fn specified_cell_width(
    style: &ComputedStyle,
    flow: WritingModeContext,
    available: Option<f32>,
    collapse: bool,
) -> ColumnWidth {
    let width = resolve_width(inline_width(style, flow).0, available).specified();
    let ColumnWidth::Length(px) = width else {
        return width;
    };
    let edges = inline_pb(&flow, &sanitize_padding(style), &sanitize_border(style));
    ColumnWidth::Length(match style.box_sizing {
        _ if collapse => px,
        BoxSizing::ContentBox => px + edges,
        BoxSizing::BorderBox => px.max(edges),
    })
}

/// The sum of the column widths that the first row and `columns` specify for a fixed table (CSS
/// Tables 3 §3.8.3). A percentage is none here, although §3.8.3 has it of a definite table width.
/// `collapse` is as in [`specified_cell_width`]; the halves of the borders are not taken off here.
pub(crate) fn fixed_sum(
    dom: &EcsDom,
    collapse: bool,
    flow: WritingModeContext,
    cells: &[CellInfo],
    columns: &[Column],
) -> f32 {
    let first_row = cells.iter().filter(|cell| cell.row == 0);
    let first_row: Vec<CellInfo> = first_row.cloned().collect();
    let width = |cell: &CellInfo| {
        let style = elidex_layout_block::get_style(dom, cell.entity);
        specified_cell_width(&style, flow, None, collapse)
    };
    let widths: Vec<ColumnWidth> = first_row.iter().map(width).collect();
    let columns: Vec<ColumnWidth> = columns.iter().map(|column| column.fixed).collect();
    let widths = fixed_column_widths(columns.len(), &first_row, &widths, &columns, 0.0);
    widths.iter().sum()
}

/// Compute column widths based on table-layout algorithm. `sizes` are the [`cell_sizes`], which
/// get their percentages of the available width here.
///
/// The automatic algorithm counts the borders of a cell in full, as its box does; CSS Tables 3
/// §3.8.2 has half the winning ones (`#11-collapsed-border-half-used-inconsistently`).
#[must_use]
pub(crate) fn compute_column_widths(
    params: &TableColumnInput<'_>,
    mut sizes: Vec<CellSizes>,
) -> Vec<f32> {
    let cells = params.cells;
    let cell_styles = params.cell_styles;
    let collapsed_borders = params.collapsed_borders;
    let is_collapse = params.is_collapse;
    let num_cols = params.num_cols;
    let available_for_cols = params.available_for_cols;
    if params.fixed_mode {
        // Fixed table layout: use first row cell widths.
        // Collect (index, &CellInfo) pairs to avoid re-searching for indices.
        let first_row: Vec<(usize, &CellInfo)> = cells
            .iter()
            .enumerate()
            .filter(|(_, c)| c.row == 0)
            .collect();
        let first_row_explicit: Vec<ColumnWidth> = first_row
            .iter()
            .map(|&(i, _)| {
                let style = &cell_styles[i];
                let available = Some(available_for_cols);
                let raw = specified_cell_width(style, params.cell_flow, available, is_collapse);
                // In the collapsing border model, subtract collapsed border half-widths
                // from explicit cell widths (CSS 2.1 §17.6.2, F-4 fix).
                if is_collapse {
                    raw.map(|w| {
                        let cb = &collapsed_borders[i];
                        (w - f32::midpoint(cb.left, cb.right)).max(0.0)
                    })
                } else {
                    raw
                }
            })
            .collect();
        let first_row_cell_infos: Vec<CellInfo> =
            first_row.iter().map(|&(_, c)| c.clone()).collect();
        let col_widths: Vec<ColumnWidth> = params
            .col_element_widths
            .iter()
            .map(|column| column.fixed)
            .collect();
        let mut widths = fixed_column_widths(
            num_cols,
            &first_row_cell_infos,
            &first_row_explicit,
            &col_widths,
            available_for_cols,
        );
        // Col element widths are already applied inside fixed_column_widths.
        // Clamp negative widths.
        for w in &mut widths {
            *w = w.max(0.0);
        }
        widths
    } else {
        for (sizes, style) in sizes.iter_mut().zip(cell_styles) {
            let (width, max) = inline_width(style, params.cell_flow);
            if sizes.width == ColumnWidth::Auto {
                sizes.width = limited_width(width, max, Some(available_for_cols));
            }
        }
        auto_column_widths(
            num_cols,
            cells,
            &sizes,
            params.col_element_widths,
            available_for_cols,
        )
    }
}
