//! Painting each part of a box that is broken over columns under the effects of its column.

use elidex_ecs::{Entity, FragmentNode};
use elidex_layout_block::column_effects::{BoxEffects, ColumnEffects, InColumns, PartEffects};
use elidex_layout_block::positioned::ColumnPart;
use elidex_plugin::transform_math::{is_affine_identity, Perspective};

use super::PaintContext;
use crate::display_list::{DisplayItem, DisplayList};

/// The broken boxes around the current box, and which of their effects are open in the
/// display list.
#[derive(Default)]
pub(crate) struct PaintColumns {
    pub(super) effects: ColumnEffects,
    open: Vec<OpenEffects>,
}

struct OpenEffects {
    key: (Entity, Option<u32>),
    transform: bool,
    clip: bool,
}

impl PaintColumns {
    /// Close all but the outermost `keep` effects.
    fn close(&mut self, keep: usize, dl: &mut DisplayList) {
        while self.open.len() > keep {
            let Some(open) = self.open.pop() else { return };
            if open.clip {
                dl.push(DisplayItem::PopClip);
            }
            if open.transform {
                dl.push(DisplayItem::PopTransform);
            }
        }
    }
}

/// Push this matrix, if it does anything.
pub(super) fn push_matrix(matrix: [f64; 6], dl: &mut DisplayList) -> bool {
    let push = !is_affine_identity(&matrix);
    if push {
        dl.push(DisplayItem::PushTransform { affine: matrix });
    }
    push
}

impl PaintContext<'_> {
    /// Open exactly these effects. Those that are open from the part before stay open.
    pub(super) fn open_exactly(&mut self, part: &PartEffects) {
        let both = self.columns.open.iter().zip(&part.boxes);
        let same = both.take_while(|(open, (key, _))| open.key == *key).count();
        self.columns.close(same, self.dl);
        for &(key, effects) in &part.boxes[same..] {
            let transform = effects.matrix.is_some_and(|m| push_matrix(m, self.dl));
            if let Some(rect) = effects.clip {
                self.dl.push(DisplayItem::PushClip {
                    rect,
                    radii: [0.0; 4],
                });
            }
            self.columns.open.push(OpenEffects {
                key,
                transform,
                clip: effects.clip.is_some(),
            });
        }
    }

    /// Before the background of the fragment in this column: open the effects around it and
    /// push its own matrix. `None` if nothing of it is seen, else whether there was a matrix.
    pub(super) fn open_fragment(&mut self, column: u32, matrix: Option<[f64; 6]>) -> Option<bool> {
        let matrix = matrix?;
        if !self.columns.effects.is_empty() {
            let part = self.columns.effects.in_column(column)?;
            self.open_exactly(&part);
        }
        Some(push_matrix(matrix, self.dl))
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
        self.columns.close(keep.unwrap_or(open.len()), self.dl);
    }
}
