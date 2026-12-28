//! The content sizes of a table (CSS Tables 3 §3.8.3 and §3.9.1), over the boxes that
//! [`crate::layout_table`] lays out.

use elidex_ecs::EcsDom;
use elidex_layout_block::intrinsic::{intrinsic_contribution, ContentQuestion};
use elidex_layout_block::{
    inline_pb, sanitize_border, sanitize_padding, IntrinsicSizes, LayoutEnv,
};
use elidex_plugin::{BorderCollapse, ComputedStyle, Size, WritingModeContext};

use crate::algo::{column_measures, CellSizes, Column};
use crate::helpers::{cell_sizes, collect_col_info, column_spacing, fixed_sum, is_fixed};
use crate::structure::{table_structure, TableStructure};

/// The min-content and max-content sizes of a table's content box on its inline axis: the
/// [`table_sizes`] that layout reads.
pub fn compute_table_intrinsic(
    dom: &mut EcsDom,
    question: &ContentQuestion<'_>,
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    let (table, style) = (question.entity(), question.style());
    let flow = env.scroll_limits.flow_for_children(dom, table, style);
    let fixes = crate::fixup::fixes_inside_layout(dom, table);
    let structure = table_structure(dom, table, fixes);
    let sizes = cell_sizes(dom, style, &structure.cells, flow, env);
    table_sizes(dom, style, flow, &structure, &sizes, env)
}

/// The min-content and max-content sizes of the content box of a table on its inline axis (CSS
/// Tables 3 §3.9.1): GRIDMIN and GRIDMAX, each at least what the captions need (CAPMIN). `sizes`
/// are the [`cell_sizes`] and `flow` is the flow of the cells.
#[allow(clippy::cast_precision_loss)] // the column count is limited
pub(crate) fn table_sizes(
    dom: &mut EcsDom,
    style: &ComputedStyle,
    flow: WritingModeContext,
    structure: &TableStructure,
    sizes: &[CellSizes],
    env: &LayoutEnv<'_>,
) -> IntrinsicSizes {
    let (cells, num_cols) = (&structure.cells, structure.num_cols);
    // A percentage of the size that is asked is cyclic (CSS Sizing 3 §5.2.1): no width.
    let (col_widths, _, _) = collect_col_info(dom, &structure.children, num_cols, None);
    let (grid_min, grid_max) = if is_fixed(style) {
        let sum = fixed_sum(dom, cells, &col_widths);
        (sum, sum)
    } else {
        let columns = column_measures(num_cols, cells, sizes, &col_widths, f32::INFINITY);
        let sum = |size: fn(&Column) -> f32| columns.iter().map(size).sum::<f32>();
        (sum(|column| column.min), sum(|column| column.max))
    };

    // §3.8.2: "For tables laid out in separated-borders mode containing at least one column, the
    // horizontal component of the computed value of the border-spacing property times one plus
    // the number of columns in the table. Otherwise, 0".
    let spacing = if num_cols == 0 {
        0.0
    } else {
        column_spacing(style) * (num_cols + 1) as f32
    };

    // §3.9.1: CAPMIN "is the largest of the table captions min-content contribution". A caption
    // is as wide as the border box of the grid.
    let indefinite = Size {
        width: None,
        height: None,
    };
    let caption_env = env.deeper();
    let caption_min = structure.captions.iter().fold(0.0_f32, |min, &caption| {
        let sizes = intrinsic_contribution(dom, caption, flow, indefinite, &caption_env);
        min.max(sizes.min_content)
    });
    let edges = match style.border_collapse {
        BorderCollapse::Collapse => 0.0,
        BorderCollapse::Separate => inline_pb(
            &WritingModeContext::new(style.writing_mode, style.direction),
            &sanitize_padding(style),
            &sanitize_border(style),
        ),
    };
    let caption_min = caption_min - edges;

    IntrinsicSizes {
        min_content: (grid_min + spacing).max(caption_min),
        max_content: (grid_max + spacing).max(caption_min),
    }
}
