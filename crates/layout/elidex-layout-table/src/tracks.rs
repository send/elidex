//! The boxes of table rows and row groups (CSS Tables 3 §3.11).

use elidex_ecs::{EcsDom, Entity};
use elidex_layout_block::table_parts::is_table_row_group;
use elidex_plugin::{LayoutBox, Rect};

use crate::RowInfo;

/// Where the rows of a laid out table are, in the table's own axes.
pub(crate) struct RowTracks<'a> {
    /// Start of the first column and end of the last one, along the inline axis.
    pub(crate) inline: (f32, f32),
    /// Where the row offsets count from, along the block axis.
    pub(crate) block_origin: f32,
    pub(crate) offsets: &'a [f32],
    pub(crate) heights: &'a [f32],
    pub(crate) horizontal: bool,
    pub(crate) layout_generation: u32,
}

impl RowTracks<'_> {
    /// Give each row, and each row group that has rows, its box. A row spans all columns
    /// and the spacing between them; a row group spans its rows and the spacing between
    /// them. Neither has margin, border or padding of its own.
    pub(crate) fn set_boxes(&self, dom: &mut EcsDom, rows: &[RowInfo]) {
        // The grid can have fewer rows than the tree.
        let rows = &rows[..rows.len().min(self.offsets.len())];
        for (index, row) in rows.iter().enumerate() {
            self.set_box(dom, row.entity, index, index);
        }
        let mut start = 0;
        for rows in rows.chunk_by(|a, b| a.group_end_row == b.group_end_row) {
            let end = start + rows.len();
            let group = dom.flat_tree_parent(rows[0].entity).filter(|&parent| {
                is_table_row_group(elidex_layout_block::get_style(dom, parent).display)
            });
            if let Some(group) = group {
                self.set_box(dom, group, start, end - 1);
            }
            start = end;
        }
    }

    fn set_box(&self, dom: &mut EcsDom, entity: Entity, first: usize, last: usize) {
        let block = self.block_origin + self.offsets[first];
        let extent = self.offsets[last] + self.heights[last] - self.offsets[first];
        let (start, end) = self.inline;
        let content = if self.horizontal {
            Rect::new(start, block, end - start, extent)
        } else {
            Rect::new(block, start, extent, end - start)
        };
        dom.set_layout_box(
            entity,
            LayoutBox {
                content,
                layout_generation: self.layout_generation,
                ..Default::default()
            },
        );
    }
}
