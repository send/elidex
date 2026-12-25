//! The box of a table cell: it fills the columns and the rows it spans, with the spacing
//! between them (CSS Tables 3 §3.11).

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::{resolve_padding, sanitize_border, UsedAssignment};
use elidex_plugin::{ComputedStyle, EdgeSizes, LayoutBox, Vector, WritingModeContext};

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

/// The padding and border of a cell along the block axis of the table.
pub(crate) fn block_edges(cell: &LayoutBox, horizontal: bool) -> f32 {
    if horizontal {
        cell.padding.vertical() + cell.border.vertical()
    } else {
        cell.padding.horizontal() + cell.border.horizontal()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Alignment {
    pub wm: WritingModeContext,
    pub free: f32,
    pub offset: f32,
}

/// Extend a cell, laid out at the start of its rows, to their end, and move its content
/// by `offset` (`vertical-align`, CSS 2 §17.5.3). The cell draws its background and takes
/// hits over the whole of it.
pub(crate) fn fill_rows(
    dom: &mut EcsDom,
    cell: Entity,
    cell_box: &mut LayoutBox,
    block_slot: f32,
    alignment: Alignment,
    is_probe: bool,
) -> Vector {
    let Alignment {
        wm,
        offset,
        free: slack,
    } = alignment;
    let horizontal = wm.is_horizontal();
    let free = (block_slot - block_extent(cell_box, horizontal)).max(0.0);
    let delta = if horizontal {
        cell_box.content.size.height += free;
        Vector::y_only(offset)
    } else {
        cell_box.content.size.width += free;
        // CSS Writing Modes 3 §6.4. Block layout starts at physical left.
        Vector::x_only(if wm.is_block_reversed() {
            slack - offset
        } else {
            offset
        })
    };
    if let Some(baseline) = &mut cell_box.first_baseline {
        *baseline += offset;
    }
    if delta != Vector::<f32>::ZERO {
        let children = dom.composed_children(cell);
        elidex_layout_block::block::shift_descendants(dom, &children, delta, is_probe);
    }
    delta
}
