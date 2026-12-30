//! Trim all inline geometry to the committed lines of the current fragment.
use super::LinePacker;

impl LinePacker {
    /// The resumed suffix was packed at this fragment's origin (CSS Break 3 §5.1).
    /// Select by line ordinal: a zero-height line and its successor can share an offset.
    pub fn truncate_fragment(&mut self, effective_line_count: usize) {
        for lines in self.flow_lines.values_mut() {
            lines.truncate(lines.partition_point(|(ordinal, _)| *ordinal < effective_line_count));
        }
        self.flow_lines.retain(|_, lines| !lines.is_empty());

        self.entity_bounds.retain(|_, bounds| {
            bounds.truncate_fragment(effective_line_count);
            !bounds.line_rects.is_empty()
        });

        self.static_positions
            .retain(|_, (ordinal, _)| *ordinal < effective_line_count);
        self.relpos_atomic_placements
            .retain(|(ordinal, ..)| *ordinal < effective_line_count);
    }
}
