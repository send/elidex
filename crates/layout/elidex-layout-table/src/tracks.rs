//! The boxes of table rows and row groups (CSS Tables 3 §3.11).

use std::collections::HashSet;

use elidex_ecs::{EcsDom, Entity, Placement};
use elidex_plugin::{LayoutBox, Rect};

use crate::RowInfo;

/// Keep the `placed` first rows, and take the boxes that a layout gave them from the other
/// rows and from the row groups that have none of the rows kept.
pub(crate) fn drop_unplaced(
    dom: &mut EcsDom,
    row_groups: &[Entity],
    rows: &mut Vec<RowInfo>,
    placed: usize,
    placement: Placement,
) {
    for row in rows.drain(placed.min(rows.len())..) {
        dom.take_output::<LayoutBox>(row.entity, placement);
    }
    let kept: HashSet<Entity> = rows.iter().filter_map(|row| row.group).collect();
    for &group in row_groups.iter().filter(|group| !kept.contains(group)) {
        dom.take_output::<LayoutBox>(group, placement);
    }
}

/// Where the rows of a laid out table are, in the table's own axes.
pub(crate) struct RowTracks<'a> {
    /// Start of the first column, and the extent from there to the end of the last one,
    /// along the inline axis.
    pub(crate) inline: (f32, f32),
    /// Where the row offsets count from, along the block axis.
    pub(crate) block_origin: f32,
    pub(crate) offsets: &'a [f32],
    pub(crate) heights: &'a [f32],
    pub(crate) horizontal: bool,
    pub(crate) layout_generation: u32,
    pub(crate) placement: Placement,
}

impl RowTracks<'_> {
    /// Give each row, and each row group that has rows, its box. A row spans all columns
    /// and the spacing between them; a row group spans its rows and the spacing between
    /// them. Neither has margin, border or padding of its own.
    pub(crate) fn set_boxes(&self, dom: &mut EcsDom, rows: &[RowInfo]) {
        for (index, row) in rows.iter().enumerate() {
            self.set_box(dom, row.entity, index, index);
        }
        let mut start = 0;
        for rows in rows.chunk_by(|a, b| a.group == b.group) {
            let end = start + rows.len();
            if let Some(group) = rows[0].group {
                self.set_box(dom, group, start, end - 1);
            }
            start = end;
        }
    }

    fn set_box(&self, dom: &mut EcsDom, entity: Entity, first: usize, last: usize) {
        let block = self.block_origin + self.offsets[first];
        let block_extent = self.offsets[last] + self.heights[last] - self.offsets[first];
        let (inline, inline_extent) = self.inline;
        let content = if self.horizontal {
            Rect::new(inline, block, inline_extent, block_extent)
        } else {
            Rect::new(block, inline, block_extent, inline_extent)
        };
        dom.put_output(
            entity,
            LayoutBox {
                content,
                layout_generation: self.layout_generation,
                ..Default::default()
            },
            self.placement,
        );
    }
}
