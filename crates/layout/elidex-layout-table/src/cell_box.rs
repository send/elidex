//! The box of a table cell: it fills the columns and the rows it spans, with the spacing
//! between them (CSS Tables 3 §3.11).

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{resolve_padding, sanitize_border, UsedAssignment};
use elidex_plugin::{ComputedStyle, EdgeSizes, LayoutBox, Vector};

/// The size a cell takes from its columns, `inline_slot` wide. Margins do not apply to
/// cells (CSS 2 §8.3).
pub(crate) fn assignment(
    style: &ComputedStyle,
    inline_slot: f32,
    wrapper_inline: f32,
    horizontal: bool,
) -> UsedAssignment {
    let padding = resolve_padding(style, wrapper_inline);
    let border = sanitize_border(style);
    let mut assigned = UsedAssignment {
        margin: EdgeSizes {
            top: Some(0.0),
            right: Some(0.0),
            bottom: Some(0.0),
            left: Some(0.0),
        },
        ..UsedAssignment::default()
    };
    if horizontal {
        let edges = padding.left + padding.right + border.left + border.right;
        assigned.content.width = Some((inline_slot - edges).max(0.0));
    } else {
        let edges = padding.top + padding.bottom + border.top + border.bottom;
        assigned.content.height = Some((inline_slot - edges).max(0.0));
    }
    assigned
}

/// The extent of a cell's border box along the block axis of the table.
pub(crate) fn block_extent(cell: &LayoutBox, horizontal: bool) -> f32 {
    let size = cell.border_box().size;
    if horizontal {
        size.height
    } else {
        size.width
    }
}

/// Extend a cell, laid out at the start of its rows, to their end, and move its content
/// by `offset` (`vertical-align`, CSS 2 §17.5.3). The cell draws its background and takes
/// hits over the whole of it.
pub(crate) fn fill_rows(
    dom: &mut EcsDom,
    cell: Entity,
    cell_box: &mut LayoutBox,
    block_slot: f32,
    offset: f32,
    horizontal: bool,
    is_probe: bool,
) -> Vector {
    let free = (block_slot - block_extent(cell_box, horizontal)).max(0.0);
    let delta = if horizontal {
        cell_box.content.size.height += free;
        Vector::y_only(offset)
    } else {
        cell_box.content.size.width += free;
        Vector::x_only(offset)
    };
    if offset > 0.0 {
        if let Some(baseline) = &mut cell_box.first_baseline {
            *baseline += offset;
        }
        let children = dom.composed_children(cell);
        elidex_layout_block::block::shift_descendants(dom, &children, delta, is_probe);
    }
    delta
}
