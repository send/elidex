//! The boxes of a table after fixup (CSS Tables 3 §2.2.1): what [`crate::layout_table`]
//! lays out, and what the fixup walk before layout visits below a table.

use elidex_ecs::{EcsDom, Entity, MAX_ANCESTOR_DEPTH};
use elidex_plugin::Display;

use crate::fixup::{fixup, has_loose_children, sources_of, Container};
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
/// Without `fixes`, only read them: the fixup walk has fixed them
/// ([`crate::fixup::fixes_inside_layout`]).
pub(crate) fn table_structure(dom: &mut EcsDom, table: Entity, fixes: bool) -> TableStructure {
    // Wrap the children that are not proper table children in anonymous rows.
    let anonymous_rows = if fixes {
        fixup(dom, table, Container::Table)
    } else {
        Vec::new()
    };

    // Collect children by role.
    let children = elidex_layout_block::composed_children_flat(dom, table);
    let (captions, row_groups, mut direct_rows) = classify_parts(dom, &children);
    // When the table is a slot that still has assigned nodes, its own children, such as a
    // row made from the others, are not in the flat tree (DOM §4.2.2).
    let found: std::collections::HashSet<Entity> = direct_rows.iter().copied().collect();
    direct_rows.extend(anonymous_rows.iter().filter(|row| !found.contains(row)));

    // Collect all rows (from row groups + direct rows).
    let rows = if fixes {
        let rows = collect_all_rows(dom, &row_groups, &direct_rows);
        // Wrap non-cell content in rows (CSS 2.1 §17.2.1 Stage 2 Rule 3).
        crate::wrap_non_cell_content_in_rows(dom, &rows);
        rows
    } else {
        let rows = crate::grid::fixed_rows(dom, &row_groups, &direct_rows);
        let loose = |parent, container| has_loose_children(dom, parent, container);
        debug_assert!(
            !loose(table, Container::Table)
                && !row_groups.iter().any(|&g| loose(g, Container::RowGroup))
                && !rows.iter().any(|row| loose(row.entity, Container::Row)),
            "table layout only reads {table:?}, which the fixup walk did not visit"
        );
        #[cfg(feature = "fixtures")]
        crate::fixup::trace::record_read(table, &row_groups, &rows);
        rows
    };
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

fn classify_parts(dom: &EcsDom, children: &[Entity]) -> (Vec<Entity>, Vec<Entity>, Vec<Entity>) {
    let mut captions: Vec<Entity> = Vec::new();
    let mut row_groups: Vec<Entity> = Vec::new();
    let mut direct_rows: Vec<Entity> = Vec::new();

    for &child in children {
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
    (captions, row_groups, direct_rows)
}

/// Visit placed row and cell boxes in the grid after table fixup. The flag
/// identifies a following box in the same table (row) or row (cell).
pub fn visit_table_text_boxes(dom: &EcsDom, table: Entity, mut visit: impl FnMut(Entity, bool)) {
    let children = elidex_layout_block::composed_children_flat(dom, table);
    let (_, groups, direct) = classify_parts(dom, &children);
    let rows = crate::grid::fixed_rows(dom, &groups, &direct);
    let (cells, cols, count) = build_cell_grid(dom, &rows);
    let placed = placed_rows(cols, count).min(rows.len());
    for (index, row) in rows.iter().take(placed).enumerate() {
        visit(row.entity, index + 1 < placed);
    }
    for (index, cell) in cells.iter().enumerate() {
        visit(
            cell.entity,
            cells
                .get(index + 1)
                .is_some_and(|next| next.row == cell.row),
        );
    }
}

/// How many rows of the grid [`crate::layout_table`] places: none without a column.
pub(crate) fn placed_rows(num_cols: usize, num_rows: usize) -> usize {
    if num_cols == 0 {
        0
    } else {
        num_rows
    }
}

/// A row or row group whose positioned descendants [`crate::layout_table`] lays out once
/// the rows are placed, against the area of the rows in `rows`.
pub(crate) struct RowOwner {
    pub(crate) entity: Entity,
    pub(crate) rows: std::ops::Range<usize>,
}

/// The rows, then the row groups, that own their positioned descendants, among the placed
/// `rows` of a grid of `num_rows` rows. Rows and row groups are sized without child
/// dispatch, so [`crate::layout_table`] lays out these descendants itself, and the fixup
/// walk before layout visits them through [`fixup_table`].
pub(crate) fn positioned_row_owners(
    dom: &EcsDom,
    rows: &[RowInfo],
    num_rows: usize,
) -> Vec<RowOwner> {
    let owns = |style: &elidex_plugin::ComputedStyle, range: &std::ops::Range<usize>| {
        elidex_layout_block::positioned::owns_positioned_descendants(style)
            && range.start < range.end
            && range.end <= num_rows
    };
    let mut owners = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let range = index..index + 1;
        if owns(&elidex_layout_block::get_style(dom, row.entity), &range) {
            owners.push(RowOwner {
                entity: row.entity,
                rows: range,
            });
        }
    }
    for group in crate::collect_row_group_infos(dom, rows) {
        let range = group.start_row..group.end_row;
        if !owns(&group.style, &range) {
            continue;
        }
        if let Some(entity) = dom.get_parent(rows[group.start_row].entity) {
            owners.push(RowOwner {
                entity,
                rows: range,
            });
        }
    }
    owners
}

/// What [`crate::layout_table`] dispatches below a table, as [`fixup_table`] returns it.
pub struct TableDispatch {
    /// The boxes it lays out as children: its captions, then the cells of its grid.
    pub parts: Vec<Entity>,
    /// The rows and row groups whose positioned descendants it lays out, with the table's
    /// own input (`positioned_row_owners`).
    pub positioned_owners: Vec<Entity>,
}

/// Run table fixup on `table` as [`crate::layout_table`] does, and return what it
/// dispatches below the table. `None` for a table that `walk_leaves_out`: it gets no
/// fixup here, and the walk visits nothing below it.
///
/// Called by the fixup walk before layout, so that no size is measured before fixup.
pub fn fixup_table(dom: &mut EcsDom, table: Entity) -> Option<TableDispatch> {
    if walk_leaves_out(dom, table) {
        return None;
    }
    let structure = table_structure(dom, table, true);
    let placed = placed_rows(structure.num_cols, structure.num_rows);
    let rows = &structure.rows[..placed.min(structure.rows.len())];
    let positioned_owners = positioned_row_owners(dom, rows, structure.num_rows)
        .into_iter()
        .map(|owner| owner.entity)
        .collect();
    Some(TableDispatch {
        parts: structure
            .captions
            .into_iter()
            .chain(structure.cells.iter().map(|cell| cell.entity))
            .collect(),
        positioned_owners,
    })
}

/// Whether the fixup walk before layout leaves `table` and everything below it to the
/// fixup calls inside layout: a slot is among the table's parts, that is, the table, one
/// of its row groups or one of its rows is a slot, or a slot is among the children that
/// fixup of one of them reads, `contents` elements looked through where fixup does so.
///
/// Fixup moves a node assigned to such a slot into an anonymous wrapper among the slot's
/// own children, which are out of the flat tree while the slot has assigned nodes (DOM
/// §4.2.2.3 find flattened slottables: fallback only when nothing is assigned), and once
/// the slot has nothing assigned its fallback shows, after fixup read the children. The
/// table's boxes after fixup are then not the ones a walk could read before it, so the
/// walk does not go below the table, and its first fixup is the one inside
/// [`crate::layout_table`]. [`in_left_out_table`] names the parents below such a table.
/// The right boxes come with `#11-anonymous-table-fixup-source-preservation` (BX-4).
///
/// Each container is read through `sources_of`, the list fixup itself reads, so the
/// predicate and fixup see the same children. Read before fixup, the walk and layout
/// agree: fixup adds only anonymous wrappers, which are not slots, moves no row group or
/// row, and moves a loose child only into a row whose children are then children the
/// table's own fixup read.
pub(crate) fn walk_leaves_out(dom: &EcsDom, table: Entity) -> bool {
    let display = |node: Entity| elidex_layout_block::try_get_style(dom, node).map(|s| s.display);
    let has_slot = |parent: Entity, container: Container| {
        dom.is_slot_element(parent)
            || sources_of(dom, parent, container)
                .into_iter()
                .any(|node| dom.is_slot_element(node))
    };
    let row =
        |node: Entity| display(node) == Some(Display::TableRow) && has_slot(node, Container::Row);
    has_slot(table, Container::Table)
        || sources_of(dom, table, Container::Table)
            .into_iter()
            .any(|child| match display(child) {
                Some(
                    Display::TableHeaderGroup | Display::TableRowGroup | Display::TableFooterGroup,
                ) => {
                    has_slot(child, Container::RowGroup)
                        || sources_of(dom, child, Container::RowGroup)
                            .into_iter()
                            .any(row)
                }
                _ => row(child),
            })
}

/// The table that `walk_leaves_out` and that `node` is, or is below, if any. The first fixup
/// of these parents is the one inside layout. The fixup walk before layout does not visit them,
/// and the assertion in `fixup` that fixup inside layout writes nothing does not apply to
/// them; both ask here.
///
/// The [`climb`] goes to each node's flat tree parent (`EcsDom::flat_tree_parent`), which is
/// how fixup and in-flow layout reach a box, or, for a node out of the flat tree, to its
/// parent in the node tree, which is how `collect_positioned_descendants` reaches a
/// positioned box from its containing block. A node out of the flat tree below a left-out table is
/// fallback content of a slot that has assigned nodes, or a node that fixup moved into an
/// anonymous wrapper among such a slot's own children; either can show once the slot's
/// assignment changes during layout, and the node tree is the one path to its table.
///
/// `outside` is an ancestor known not to be below a left-out table, where the climb stops:
/// the walk passes the containing block it collected `node` from. `None` climbs to the top.
/// The climb reads the display of each node on the way and runs `walk_leaves_out` on each
/// table, so on a page without slots it costs the climb and the children of the tables,
/// row groups and rows on it.
pub fn in_left_out_table(dom: &EcsDom, node: Entity, outside: Option<Entity>) -> Option<Entity> {
    climb(dom, node, outside, |current| {
        let table = elidex_layout_block::try_get_style(dom, current)
            .is_some_and(|style| matches!(style.display, Display::Table | Display::InlineTable));
        table && walk_leaves_out(dom, current)
    })
}

/// The first of `node` and its ancestors below `outside` that is `found`.
pub(crate) fn climb(
    dom: &EcsDom,
    node: Entity,
    outside: Option<Entity>,
    found: impl Fn(Entity) -> bool,
) -> Option<Entity> {
    let mut current = node;
    for _ in 0..MAX_ANCESTOR_DEPTH {
        if Some(current) == outside {
            return None;
        }
        if found(current) {
            return Some(current);
        }
        current = dom
            .flat_tree_parent(current)
            .or_else(|| dom.get_parent(current))?;
    }
    None
}
