//! The clips and transforms that are open in the display list around the current box.
//!
//! `overflow` does not clip a box whose containing block is outside the clipping box (CSS 2
//! §11.1.1), so such a box is painted while the clips inside its containing block are closed.

use elidex_ecs::Entity;
use elidex_layout_block::positioned::nodes_inside_containing_box;
use elidex_plugin::transform_math::is_affine_identity;
use elidex_plugin::{Position, Rect};

use super::PaintContext;
use crate::display_list::DisplayItem;

/// Something open around the content of a box.
pub(crate) enum Open {
    Transform,
    /// With the box that clips, and what is needed to open it again.
    Clip(Entity, Rect),
}

impl PaintContext<'_> {
    /// CSS Masking 1 §2: preserve a single clip for the composited siblings.
    /// Only a descendant that actually leaves a clip (CSS 2 §11.1.1)
    /// requires moving its enclosing opacity group outside that clip.
    pub(super) fn opacity_boundary(&mut self, item: DisplayItem) {
        if matches!(self.open.last(), Some(Open::Clip(..))) {
            if let DisplayItem::PushOpacity { .. } = item {
                self.clipped_groups.push((self.dl.len(), self.open.len()));
            } else if let Some((start, keep)) = self.clipped_groups.pop() {
                self.finish_clipped_group(start, keep);
                return;
            }
        }
        self.dl.push(item);
    }

    /// A column fragment is replayed after its contents have been painted.
    /// Count only clip pops whose matching pushes precede this fragment.
    pub(super) fn opacity_fragment(&mut self, alpha: f32, items: &mut Vec<DisplayItem>) {
        let start = self.dl.len();
        self.dl.push(DisplayItem::PushOpacity { alpha });
        let mut depth = self.open.len();
        let mut keep = depth;
        if matches!(self.open.last(), Some(Open::Clip(..))) {
            for item in items.iter() {
                match item {
                    DisplayItem::PushClip { .. } => depth += 1,
                    DisplayItem::PopClip => {
                        depth -= 1;
                        keep = keep.min(depth);
                    }
                    _ => {}
                }
            }
        }
        self.dl.0.append(items);
        self.finish_clipped_group(start, keep);
    }

    fn finish_clipped_group(&mut self, start: usize, keep: usize) {
        if keep >= self.open.len() {
            self.dl.push(DisplayItem::PopOpacity);
            return;
        }
        // Only trailing clips can be left. Keep any common outer clip
        // around the whole sibling sequence, even for a nested escape.
        let clips = &self.open[keep..];
        let reopen = || {
            clips.iter().filter_map(|effect| match effect {
                Open::Clip(_, rect) => Some(DisplayItem::PushClip {
                    rect: *rect,
                    radii: [0.; 4],
                }),
                Open::Transform => None,
            })
        };
        let close = || clips.iter().map(|_| DisplayItem::PopClip);
        let push = self.dl.0[start].clone();
        self.dl
            .0
            .splice(start..=start, close().chain([push]).chain(reopen()));
        self.dl.0.extend(close());
        self.dl.push(DisplayItem::PopOpacity);
        self.dl.0.extend(reopen());
    }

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
    pub(super) fn leave_clips(&mut self, entity: Entity, position: Position) -> Vec<Open> {
        let keep = self.open.len() - self.clips_to_leave(entity, position);
        if keep < self.open.len() {
            for (_, floor) in &mut self.clipped_groups {
                *floor = (*floor).min(keep);
            }
        }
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
    fn clips_to_leave(&self, entity: Entity, position: Position) -> usize {
        if !matches!(self.open.last(), Some(Open::Clip(..))) {
            return 0;
        }
        let mut inside = nodes_inside_containing_box(self.dom, entity, position);
        let clips = self.open.iter().rev().map_while(|open| match open {
            Open::Clip(entity, _) => Some(*entity),
            Open::Transform => None,
        });
        clips
            .take_while(|&clip| inside.any(|node| node == clip))
            .count()
    }
}
