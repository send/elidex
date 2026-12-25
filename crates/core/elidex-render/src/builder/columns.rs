//! Painting each part of a box that is broken over columns under the effects of its column.

use elidex_ecs::{Entity, FragmentNode};
use elidex_layout_block::column_effects::{BoxEffects, ColumnEffects, InColumns, PartEffects};
use elidex_layout_block::positioned::ColumnPart;
use elidex_plugin::transform_math::Perspective;

use super::PaintContext;

/// The broken boxes around the current box, and which of their effects are open in the
/// display list.
#[derive(Default)]
pub(crate) struct PaintColumns {
    pub(super) effects: ColumnEffects,
    open: Vec<OpenEffects>,
}

struct OpenEffects {
    key: (Entity, Option<u32>),
    /// How much was open in [`PaintContext::open`] before them.
    outside: usize,
}

impl PaintContext<'_> {
    /// Close all but the outermost `keep` effects.
    fn close_effects(&mut self, keep: usize) {
        if let Some(outside) = self.columns.open.get(keep).map(|open| open.outside) {
            self.columns.open.truncate(keep);
            self.close_to(outside);
        }
    }

    /// Open exactly these effects. Those that are open from the part before stay open.
    pub(super) fn open_exactly(&mut self, part: &PartEffects) {
        let both = self.columns.open.iter().zip(&part.boxes);
        let same = both.take_while(|(open, (key, _))| open.key == *key).count();
        self.close_effects(same);
        for &(key, effects) in &part.boxes[same..] {
            let outside = self.open.len();
            self.columns.open.push(OpenEffects { key, outside });
            if let Some(matrix) = effects.matrix {
                self.open_transform(matrix);
            }
            if let Some(rect) = effects.clip {
                self.open_clip(key.0, rect);
            }
        }
    }

    /// Before the background of the fragment in this column: open the effects around it and
    /// its own matrix. `None` if nothing of it is seen, else what to close that matrix to.
    pub(super) fn open_fragment(&mut self, column: u32, matrix: Option<[f64; 6]>) -> Option<usize> {
        let matrix = matrix?;
        if !self.columns.effects.is_empty() {
            let part = self.columns.effects.in_column(column)?;
            self.open_exactly(&part);
        }
        let outside = self.open.len();
        self.open_transform(matrix);
        Some(outside)
    }

    /// Open the effects around the marker of a list item with these fragments: those around the
    /// first if it is broken. `false` if the marker is not seen.
    pub(super) fn open_for_marker(&mut self, item: Entity, fragments: &[&FragmentNode]) -> bool {
        let effects = &self.columns.effects;
        if effects.is_empty() {
            return true;
        }
        let part = match fragments.first() {
            Some(node) if effects.breaks(fragments) => effects.in_column(node.fragmentainer),
            _ => effects.of_part(self.dom, ColumnPart::Node(item)),
        };
        part.is_some_and(|part| {
            self.open_exactly(&part);
            true
        })
    }

    /// Open the effects around a part of the current box. `None` if nothing of it is seen.
    pub(super) fn open_effects(&mut self, part: ColumnPart) -> Option<PartEffects> {
        let part = self.columns.effects.of_part(self.dom, part)?;
        self.open_exactly(&part);
        Some(part)
    }

    /// Paint a child with `paint`, which gets the perspective for it, and how it is in columns
    /// itself. If the current box is broken, the child is under the effects of its column.
    pub(super) fn paint_child(
        &mut self,
        child: Entity,
        perspective: &Perspective,
        paint: impl FnOnce(&mut Self, &Perspective, Option<InColumns>),
    ) {
        let Some((part, in_columns)) = self.columns.effects.of_child(self.dom, child) else {
            return;
        };
        let Some(part) = part else {
            return paint(self, perspective, in_columns);
        };
        self.open_exactly(&part);
        if part.is_open {
            return paint(self, &part.perspective, in_columns);
        }
        let around = std::mem::take(&mut self.columns);
        paint(self, &part.perspective, in_columns);
        self.columns = around;
    }

    /// Paint the content of a broken or open box with `paint`.
    pub(super) fn paint_content(&mut self, effects: BoxEffects, paint: impl FnOnce(&mut Self)) {
        let entity = effects.entity();
        let pushed = self.columns.effects.push(effects);
        paint(self);
        if !pushed {
            return;
        }
        self.columns.effects.pop();
        let open = &self.columns.open;
        let keep = open.iter().position(|open| open.key.0 == entity);
        self.close_effects(keep.unwrap_or(open.len()));
    }
}
