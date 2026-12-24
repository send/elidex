//! The clips and transforms that are open in the display list around the current box.
//!
//! `overflow` does not clip a box whose containing block is outside the clipping box (CSS 2
//! §11.1.1), so such a box is painted while the clips inside its containing block are closed.

use elidex_ecs::{Entity, MAX_ANCESTOR_DEPTH};
use elidex_layout_block::positioned::containing_box_of;
use elidex_plugin::transform_math::is_affine_identity;
use elidex_plugin::Rect;

use super::PaintContext;
use crate::display_list::DisplayItem;

/// Something open around the content of a box.
pub(crate) enum Open {
    Transform,
    /// With the box that clips, and what is needed to open it again.
    Clip(Entity, Rect),
}

impl PaintContext<'_> {
    /// Open this matrix, if it does anything.
    pub(super) fn open_transform(&mut self, affine: [f64; 6]) {
        if !is_affine_identity(&affine) {
            self.dl.push(DisplayItem::PushTransform { affine });
            self.open.push(Open::Transform);
        }
    }

    pub(super) fn open_clip(&mut self, entity: Entity, rect: Rect) {
        self.dl.push(DisplayItem::PushClip {
            rect,
            radii: [0.0; 4],
        });
        self.open.push(Open::Clip(entity, rect));
    }

    /// Close all but the outermost `keep`.
    pub(super) fn close_to(&mut self, keep: usize) {
        while self.open.len() > keep {
            let Some(open) = self.open.pop() else { return };
            self.dl.push(match open {
                Open::Transform => DisplayItem::PopTransform,
                Open::Clip(..) => DisplayItem::PopClip,
            });
        }
    }

    /// Close the clips that do not cut this absolute or fixed box, for
    /// [`Self::open_again`] after it.
    pub(super) fn leave_clips(&mut self, entity: Entity) -> Vec<Open> {
        let keep = self.open.len() - self.clips_to_leave(entity);
        let left = self.open.split_off(keep);
        self.dl.0.extend(left.iter().map(|_| DisplayItem::PopClip));
        left
    }

    pub(super) fn open_again(&mut self, left: Vec<Open>) {
        for open in left {
            if let Open::Clip(entity, rect) = open {
                self.open_clip(entity, rect);
            }
        }
    }

    /// How many of the innermost clips are of boxes between `entity` and its containing block.
    /// None further out than an open transform, so that the two stay nested, and none further
    /// out than the clip of a shadow tree that `entity` is slotted into: layout does not say if
    /// a box there contains it (`#11-layout-physical-children-in-shadow-hosts`).
    fn clips_to_leave(&self, entity: Entity) -> usize {
        if !matches!(self.open.last(), Some(Open::Clip(..))) {
            return 0;
        }
        let block = containing_box_of(self.dom, entity);
        let up = std::iter::successors(Some(entity), |&node| self.dom.get_parent(node));
        let inside = up.skip(1).take(MAX_ANCESTOR_DEPTH);
        let mut inside = inside.take_while(|&node| Some(node) != block);
        let clips = self.open.iter().rev().map_while(|open| match open {
            Open::Clip(entity, _) => Some(*entity),
            Open::Transform => None,
        });
        clips
            .take_while(|&clip| inside.any(|node| node == clip))
            .count()
    }
}
