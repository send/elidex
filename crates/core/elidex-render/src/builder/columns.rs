//! Painting each part of a box that is broken over columns under the effects of its column.

use elidex_ecs::{Entity, FragmentNode};
use elidex_layout_block::column_effects::{
    fragments_to_paint, BoxEffects, ColumnEffects, InColumns, PartEffects,
};
use elidex_layout_block::positioned::ColumnPart;
use elidex_plugin::transform_math::Perspective;

use super::{DisplayItem, PaintContext};

/// The broken boxes around the current box, and which of their effects are open in the
/// display list.
#[derive(Default)]
pub(crate) struct PaintColumns {
    pub(super) effects: ColumnEffects,
    open: Vec<OpenEffects>,
    /// Only allocated for a broken box that establishes an opacity group.
    group: Option<Box<FragmentGroup>>,
}

/// CSS Break 3 §5.5. Background and descendants arrive in different
/// passes. Accumulate their balanced display-list ranges by fragment.
pub(super) struct FragmentGroup {
    owner: Entity,
    first: u32,
    active: usize,
    start: usize,
    parts: Vec<Vec<DisplayItem>>,
}

struct OpenEffects {
    key: (Entity, Option<u32>),
    /// How much was open in [`PaintContext::open`] before them.
    outside: usize,
}

/// How to close this box on every exit from walk, including hidden backs.
pub(super) enum Opacity {
    None,
    Single,
    Parts(f32, Option<Box<FragmentGroup>>),
}

impl PaintContext<'_> {
    pub(super) fn begin_opacity(
        &mut self,
        entity: Entity,
        alpha: Option<f32>,
        fragments: &[&FragmentNode],
        is_open: bool,
    ) -> Opacity {
        let Some(alpha) = alpha else {
            return Opacity::None;
        };
        if !fragments.is_empty() {
            return Opacity::Parts(alpha, self.begin_fragments(entity, fragments));
        }
        if is_open {
            if let Some(parts) = self.begin_open_parts(entity, alpha) {
                return parts;
            }
        }
        self.opacity_boundary(DisplayItem::PushOpacity { alpha });
        Opacity::Single
    }

    /// An open inline has only one box, but its content can change
    /// columns. Use the enclosing broken box's keys for its pieces and
    /// replay its initial effects inside the first piece.
    fn begin_open_parts(&mut self, entity: Entity, alpha: f32) -> Option<Opacity> {
        let part = self
            .columns
            .effects
            .of_part(self.dom, ColumnPart::Node(entity))?;
        let owner = part
            .boxes
            .iter()
            .rev()
            .find_map(|&((owner, column), _)| column.map(|_| owner))?;
        let nodes = fragments_to_paint(self.dom, owner);
        nodes.first()?;
        let outer = self.begin_fragments(owner, &nodes);
        self.open_exactly(&part);
        Some(Opacity::Parts(alpha, outer))
    }

    pub(super) fn end_opacity(&mut self, opacity: Opacity) {
        match opacity {
            Opacity::None => {}
            Opacity::Single => self.opacity_boundary(DisplayItem::PopOpacity),
            Opacity::Parts(alpha, outer) => self.finish_fragments(alpha, outer),
        }
    }

    fn begin_fragments(
        &mut self,
        owner: Entity,
        nodes: &[&FragmentNode],
    ) -> Option<Box<FragmentGroup>> {
        self.close_effects(0);
        self.columns.group.replace(Box::new(FragmentGroup {
            owner,
            first: nodes[0].fragmentainer,
            active: 0,
            start: self.dl.len(),
            parts: (0..nodes.len()).map(|_| Vec::new()).collect(),
        }))
    }

    pub(super) fn select_fragment(&mut self, column: u32) {
        let Some(group) = &self.columns.group else {
            return;
        };
        // As in BoxEffects::at, columns past the last use the last fragment.
        let index = column
            .checked_sub(group.first)
            .map_or(usize::MAX, |i| i as usize)
            .min(group.parts.len() - 1);
        if index == group.active {
            return;
        }
        self.close_effects(0);
        if let Some(group) = &mut self.columns.group {
            group.parts[group.active].extend(self.dl.0.drain(group.start..));
            group.active = index;
        }
    }

    fn finish_fragments(&mut self, alpha: f32, outer: Option<Box<FragmentGroup>>) {
        self.close_effects(0);
        let Some(mut group) = std::mem::replace(&mut self.columns.group, outer) else {
            return;
        };
        group.parts[group.active].extend(self.dl.0.drain(group.start..));
        for (index, mut items) in group.parts.into_iter().enumerate() {
            if items.is_empty() {
                continue;
            }
            self.select_fragment(group.first + u32::try_from(index).expect("column index"));
            self.opacity_fragment(alpha, &mut items);
        }
    }

    /// Close all but the outermost `keep` effects.
    fn close_effects(&mut self, keep: usize) {
        if let Some(outside) = self.columns.open.get(keep).map(|open| open.outside) {
            self.columns.open.truncate(keep);
            self.close_to(outside);
        }
    }

    /// Open exactly these effects. Those that are open from the part before stay open.
    pub(super) fn open_exactly(&mut self, part: &PartEffects) {
        if let Some(group) = &self.columns.group {
            if let Some(column) = part
                .boxes
                .iter()
                .find_map(|&((entity, column), _)| column.filter(|_| entity == group.owner))
            {
                self.select_fragment(column);
            }
        }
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
        // Check before changing column, clip or scroll state. The walk
        // checks again inside the callback, after entering its own frame.
        if elidex_layout_block::limit::stop_if(false) {
            return;
        }
        let Some((part, in_columns)) = self.columns.effects.of_child(self.dom, child) else {
            return;
        };
        let Some(part) = part else {
            return paint(self, perspective, in_columns);
        };
        self.open_exactly(&part);
        let perspective = part.child_perspective(perspective);
        if part.is_open {
            return paint(self, &perspective, in_columns);
        }
        let around = std::mem::take(&mut self.columns);
        paint(self, &perspective, in_columns);
        self.columns = around;
    }

    /// Paint the content of a broken or open box with `paint`.
    pub(super) fn paint_content(&mut self, effects: BoxEffects, paint: impl FnOnce(&mut Self)) {
        let entity = effects.entity();
        let grouped = self
            .columns
            .group
            .as_ref()
            .is_some_and(|group| group.owner == entity);
        let pushed = self.columns.effects.push_for_parts(effects, grouped);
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
