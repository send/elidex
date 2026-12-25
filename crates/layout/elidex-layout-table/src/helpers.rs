//! Helper functions for table layout (extracted from `lib.rs`).
//!
//! Contains column width computation, cell positioning helpers,
//! and the `TableColumnInput` parameter struct.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_layout_block::{
    horizontal_pb, FormattingDispatch, ItemContext, LayoutEnv, LayoutInput, PercentageBasis,
    UsedAssignment,
};
use elidex_plugin::{
    ComputedStyle, CssSize, Display, EdgeSizes, LayoutBox, Point, Rect, TableLayout,
    WritingModeContext,
};

use crate::algo::{auto_column_widths, fixed_column_widths, CollapsedBorders};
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
/// Returns `(col_widths, col_styles, col_group_infos)` where:
/// - `col_widths[c]` is the resolved pixel width from the `<col>` covering column `c` (if any)
/// - `col_styles[c]` is the `ComputedStyle` of the `<col>` covering column `c` (if any)
/// - `col_group_infos` records each `<colgroup>` range and style
#[must_use]
pub(crate) fn collect_col_info(
    dom: &EcsDom,
    children: &[Entity],
    num_cols: usize,
    available_for_cols: f32,
) -> (
    Vec<Option<f32>>,
    Vec<Option<ComputedStyle>>,
    Vec<ColGroupBorderInfo>,
) {
    let mut widths = vec![None::<f32>; num_cols];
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
                let mut col_child = dom.get_first_child(child);
                while let Some(cc) = col_child {
                    if col_idx >= num_cols {
                        break;
                    }
                    let cc_style = elidex_layout_block::get_style(dom, cc);
                    if cc_style.display == Display::TableColumn {
                        let span = col_span_count(dom, cc);
                        let w = resolve_col_width(&cc_style, available_for_cols)
                            .or_else(|| resolve_col_width(&child_style, available_for_cols));
                        for _ in 0..span {
                            if col_idx < num_cols {
                                if widths[col_idx].is_none() {
                                    widths[col_idx] = w;
                                }
                                styles[col_idx] = Some(cc_style.clone());
                                col_idx += 1;
                            }
                        }
                    }
                    col_child = dom.get_next_sibling(cc);
                }
                // If the colgroup has no col children, apply its span attribute.
                if col_idx == group_start {
                    let span = col_span_count(dom, child);
                    for _ in 0..span {
                        if col_idx < num_cols {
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
                let w = resolve_col_width(&child_style, available_for_cols);
                for _ in 0..span {
                    if col_idx < num_cols {
                        if widths[col_idx].is_none() {
                            widths[col_idx] = w;
                        }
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

/// Resolve a `<col>` or `<colgroup>` element's width to pixels.
fn resolve_col_width(style: &ComputedStyle, available: f32) -> Option<f32> {
    // CSS Values 4 §10.11 applies to columns, column groups and cells.
    if style.width.is_mixed() {
        return None;
    }
    style
        .width
        .used_value(Some(available))
        .filter(|px| px.is_finite() && *px > 0.)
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
    pub(crate) style: &'a ComputedStyle,
    /// The flow the table has as its cells' containing block.
    pub(crate) cell_flow: elidex_plugin::WritingModeContext,
    pub(crate) cells: &'a [CellInfo],
    pub(crate) cell_styles: &'a [ComputedStyle],
    pub(crate) collapsed_borders: &'a [CollapsedBorders],
    /// Per-column widths from `<col>`/`<colgroup>` elements (CSS 2.1 §17.5.2.1).
    /// `None` means the column has no col-specified width.
    pub(crate) col_element_widths: &'a [Option<f32>],
    pub(crate) num_cols: usize,
    pub(crate) available_for_cols: f32,
    pub(crate) is_collapse: bool,
}

/// Compute column widths based on table-layout algorithm.
///
/// In the collapsing border model, cell intrinsic widths are adjusted by
/// subtracting the collapsed border half-widths (CSS 2.1 §17.6.2).
#[must_use]
pub(crate) fn compute_column_widths(
    dom: &mut EcsDom,
    params: &TableColumnInput<'_>,
    env: &LayoutEnv<'_>,
) -> Vec<f32> {
    let style = params.style;
    let cells = params.cells;
    let cell_styles = params.cell_styles;
    let collapsed_borders = params.collapsed_borders;
    let is_collapse = params.is_collapse;
    let num_cols = params.num_cols;
    let available_for_cols = params.available_for_cols;
    if style.table_layout == TableLayout::Fixed && !style.width.is_auto() {
        // Fixed table layout: use first row cell widths.
        // Collect (index, &CellInfo) pairs to avoid re-searching for indices.
        let first_row: Vec<(usize, &CellInfo)> = cells
            .iter()
            .enumerate()
            .filter(|(_, c)| c.row == 0)
            .collect();
        let first_row_explicit: Vec<Option<f32>> = first_row
            .iter()
            .map(|&(i, _)| {
                let cs = &cell_styles[i];
                let raw = resolve_col_width(cs, available_for_cols);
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
        let mut widths = fixed_column_widths(
            num_cols,
            &first_row_cell_infos,
            &first_row_explicit,
            params.col_element_widths,
            available_for_cols,
        );
        // Col element widths are already applied inside fixed_column_widths.
        // Clamp negative widths.
        for w in &mut widths {
            *w = w.max(0.0);
        }
        widths
    } else {
        // Auto table layout: measure cell intrinsic widths.
        let cell_widths: Vec<(f32, f32)> = cells
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                // Layout cell with a very small width to get min-content,
                // and with a very large width to get max-content.
                // CSS Tables 3 §3.8.2 and CSS Sizing 3 §5.2.1: cyclic
                // percentage padding contributes zero in both probes. Take
                // the offsets from the box the child actually measured.
                let mut measure = |available| {
                    let basis =
                        elidex_layout_block::PercentageBasis::new(None, None, params.cell_flow);
                    let input = LayoutInput::probe(env, basis, available);
                    let lb = env.dispatch.layout(dom, cell.entity, &input).layout_box;
                    lb.content.size.width + horizontal_pb(&lb.padding, &lb.border)
                };
                let mut min_w = measure(1.);
                let mut max_w = measure(f32::MAX / 4.);

                // In the collapsing border model, subtract collapsed border half-widths
                // from intrinsic sizes (CSS 2.1 §17.6.2).
                if is_collapse {
                    let cb = &collapsed_borders[i];
                    let border_adj = f32::midpoint(cb.left, cb.right);
                    min_w = (min_w - border_adj).max(0.0);
                    max_w = (max_w - border_adj).max(0.0);
                }
                (min_w.max(0.0), max_w.max(min_w))
            })
            .collect();
        let mut widths = auto_column_widths(num_cols, cells, &cell_widths, available_for_cols);
        // Apply col element widths as minimum constraints (CSS 2.1 §17.5.2.2).
        for (col, w) in widths.iter_mut().enumerate() {
            if let Some(Some(col_w)) = params.col_element_widths.get(col) {
                *w = w.max(*col_w);
            }
        }
        widths
    }
}
