//! The boxes of a table after fixup (CSS Tables 3 §2.2.1): what [`crate::layout_table`]
//! lays out, and what the fixup walk before layout visits below a table.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::Display;

use crate::fixup::{fixup, Container};
use crate::{build_cell_grid, collect_all_rows, CellInfo, RowInfo};

/// A table's parts once fixup has run on the table, its row groups and its rows.
pub(crate) struct TableStructure {
    /// The table's children with `contents` elements looked through.
    pub(crate) children: Vec<Entity>,
    pub(crate) captions: Vec<Entity>,
    pub(crate) row_groups: Vec<Entity>,
    pub(crate) rows: Vec<RowInfo>,
    /// The cells of the grid: none of a row past the row limits, none past the column limit.
    pub(crate) cells: Vec<CellInfo>,
    pub(crate) num_cols: usize,
    pub(crate) num_rows: usize,
}

/// Run fixup on `table` (direct cells and loose children into rows), on each of its row
/// groups (non-rows into rows) and on each row (non-cells into cells), then build the grid.
pub(crate) fn table_structure(dom: &mut EcsDom, table: Entity) -> TableStructure {
    // Wrap the children that are not proper table children in anonymous rows.
    let anonymous_rows = fixup(dom, table, Container::Table);

    // Collect children by role.
    let children = elidex_layout_block::composed_children_flat(dom, table);
    let mut captions: Vec<Entity> = Vec::new();
    let mut row_groups: Vec<Entity> = Vec::new();
    let mut direct_rows: Vec<Entity> = Vec::new();

    for &child in &children {
        let child_style = elidex_layout_block::get_style(dom, child);
        match child_style.display {
            Display::TableCaption => captions.push(child),
            Display::TableHeaderGroup | Display::TableRowGroup | Display::TableFooterGroup => {
                row_groups.push(child);
            }
            Display::TableRow => direct_rows.push(child),
            // Columns are read separately by table layout. After fixup, what is left has no box.
            _ => {}
        }
    }
    // When the table is a slot that still has assigned nodes, its own children, such as a
    // row made from the others, are not in the flat tree (DOM §4.2.2).
    let found: std::collections::HashSet<Entity> = direct_rows.iter().copied().collect();
    direct_rows.extend(anonymous_rows.iter().filter(|row| !found.contains(row)));

    // Collect all rows (from row groups + direct rows).
    let rows = collect_all_rows(dom, &row_groups, &direct_rows);
    // Wrap non-cell content in rows (CSS 2.1 §17.2.1 Stage 2 Rule 3).
    crate::wrap_non_cell_content_in_rows(dom, &rows);
    // Build cell grid from rows.
    let (cells, num_cols, num_rows) = build_cell_grid(dom, &rows);

    TableStructure {
        children,
        captions,
        row_groups,
        rows,
        cells,
        num_cols,
        num_rows,
    }
}

/// Run table fixup on `table` as [`crate::layout_table`] does, and return the boxes it
/// dispatches: its captions, then the cells of its grid. `None` for a table that
/// `walk_leaves_out`: it gets no fixup here, and the walk visits nothing below it.
///
/// Called by the fixup walk before layout, so that no size is measured before fixup.
pub fn fixup_table(dom: &mut EcsDom, table: Entity) -> Option<Vec<Entity>> {
    if walk_leaves_out(dom, table) {
        return None;
    }
    let structure = table_structure(dom, table);
    Some(
        structure
            .captions
            .into_iter()
            .chain(structure.cells.iter().map(|cell| cell.entity))
            .collect(),
    )
}

/// Whether the fixup walk before layout leaves `table` and everything below it to the
/// fixup calls inside layout: the table, one of its row groups or one of its rows is a
/// slot.
///
/// Fixup moves a node assigned to such a slot into an anonymous wrapper among the slot's
/// own children, which are out of the flat tree while the slot has assigned nodes (DOM
/// §4.2.2.3 find flattened slottables: fallback only when nothing is assigned). The table's
/// boxes after fixup are then not the ones a walk could read before it, so the walk does
/// not go below the table, and its first fixup is the one inside [`crate::layout_table`],
/// which runs under [`crate::fixup::LeftOutLayout`] there. The right boxes come with
/// `#11-anonymous-table-fixup-source-preservation` (BX-4).
///
/// Read before fixup, the walk and layout agree: fixup adds only anonymous wrappers, which
/// are not slots, and moves no row group or row.
pub(crate) fn walk_leaves_out(dom: &EcsDom, table: Entity) -> bool {
    let slot_row = |node: Entity| {
        elidex_layout_block::get_style(dom, node).display == Display::TableRow
            && dom.is_slot_element(node)
    };
    dom.is_slot_element(table)
        || elidex_layout_block::composed_children_flat(dom, table)
            .into_iter()
            .any(
                |child| match elidex_layout_block::get_style(dom, child).display {
                    Display::TableHeaderGroup
                    | Display::TableRowGroup
                    | Display::TableFooterGroup => {
                        dom.is_slot_element(child)
                            || dom.composed_children(child).into_iter().any(slot_row)
                    }
                    Display::TableRow => dom.is_slot_element(child),
                    _ => false,
                },
            )
}
