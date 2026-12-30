//! Under which transforms, perspectives and clips a part of a box that is broken over columns
//! is painted and hit.
//!
//! css-break-3 §5.5: graphical effects "are applied per fragment", so a broken box has its
//! effects once for each fragment. Its children are still visited once: the painter and hit
//! testing keep the effects of the boxes around them in a [`ColumnEffects`], and ask it for
//! those of the column in which a child lies.

use elidex_ecs::{EcsDom, Entity, FragmentNode, MAX_ANCESTOR_DEPTH};
use elidex_plugin::transform_math::{
    apply_affine, compute_element_transform, invert_affine, is_affine_identity, mul_affine,
    resolve_child_perspective, Perspective,
};
use elidex_plugin::{BoxDecorationBreak, ComputedStyle, Display, Overflow, Point, Rect};

use crate::positioned::{column_of, fragment_flow, ColumnPart, ColumnPlace};
use crate::slice;
use crate::table_parts::is_table_row_track;

/// The fragments of a box that is painted and hit in each of them. Empty for every other box,
/// which is painted and hit in its `LayoutBox`.
#[must_use]
pub fn fragments_to_paint(dom: &EcsDom, entity: Entity) -> Vec<&FragmentNode> {
    let tree = dom.fragment_tree();
    if !tree.is_consumable(entity) {
        return Vec::new();
    }
    tree.fragments_for(entity).collect()
}

/// A box that has content in more than one column.
#[derive(Debug)]
pub enum InColumns<'a> {
    /// With its [`fragments_to_paint`], of which there is at least one.
    Broken(Vec<&'a FragmentNode>),
    /// See [`ColumnPlace::is_open`].
    Open,
}

impl<'a> InColumns<'a> {
    /// `None` without fragments.
    fn broken(fragments: Vec<&'a FragmentNode>) -> Option<Self> {
        (!fragments.is_empty()).then_some(Self::Broken(fragments))
    }
}

/// If an area that is drawn with this matrix covers a point: the point in the coordinates of
/// the area. Nothing is drawn with a matrix that has no inverse (CSS Transforms 1 §8).
#[must_use]
pub fn point_in_drawn(area: &Rect, matrix: [f64; 6], point: Point) -> Option<Point> {
    let local = if is_affine_identity(&matrix) {
        point
    } else {
        let local = apply_affine(&invert_affine(matrix)?, point.to_f64());
        local.is_finite().then(|| local.to_f32())?
    };
    area.contains(local).then_some(local)
}

/// How far a clip goes along an axis that it does not cut: finite, for the matrices. Further out
/// an `f32` does not hold every whole pixel.
const UNCUT: f32 = 16_777_216.0;

/// The area to which `overflow` clips the content of a box, for the painter and hit testing.
/// Each axis is cut by itself. `overflow` does not apply to rows and inline boxes (CSS Overflow 3
/// §3.1).
#[must_use]
pub fn overflow_clip(style: &ComputedStyle, padding_box: Rect) -> Option<Rect> {
    let far = |overflow: Overflow| if overflow.clips() { 0.0 } else { UNCUT };
    let (x, y) = (far(style.overflow_x), far(style.overflow_y));
    let Rect { origin, size } = padding_box;
    let applies = !is_table_row_track(style.display) && style.display != Display::Inline;
    (applies && style.clips_overflow()).then(|| {
        let (width, height) = (size.width + 2.0 * x, size.height + 2.0 * y);
        Rect::new(origin.x - x, origin.y - y, width, height)
    })
}

/// Whether an [`overflow_clip`] that is drawn with this matrix leaves a point out.
#[must_use]
pub fn is_clipped_away(clip: Option<Rect>, matrix: [f64; 6], point: Point) -> bool {
    clip.is_some_and(|clip| point_in_drawn(&clip, matrix, point).is_none())
}

/// The effects of one fragment.
#[derive(Clone, Copy, Debug)]
pub struct FragmentEffects {
    /// `None` if the fragment shows its back and that is hidden: then nothing of it is seen.
    pub matrix: Option<[f64; 6]>,
    /// For the children of the box.
    pub perspective: Perspective,
    /// The [`overflow_clip`] of the content.
    pub clip: Option<Rect>,
}

impl FragmentEffects {
    fn identity() -> Self {
        Self {
            matrix: Some(elidex_plugin::transform_math::IDENTITY),
            perspective: Perspective::default(),
            clip: None,
        }
    }

    fn new(style: &ComputedStyle, border_box: Rect, outer: &Perspective) -> Self {
        Self {
            matrix: compute_element_transform(style, &border_box, outer),
            perspective: resolve_child_perspective(style, &border_box),
            clip: None,
        }
    }
}

/// The effects of one box in each of its columns.
#[derive(Debug)]
pub struct BoxEffects {
    entity: Entity,
    /// The multicol container that breaks the box. `None` for an open box
    /// ([`ColumnPlace::is_open`]), which is in one column but has content in others.
    container: Option<Entity>,
    /// The column of the first of `fragments`. The others are in the columns after it, without
    /// a gap ([`fragment_or_last`](elidex_ecs::FragmentTree::fragment_or_last)).
    first_column: u32,
    /// Of an open box one, that of its `LayoutBox`. Never empty.
    fragments: Vec<FragmentEffects>,
}

impl BoxEffects {
    /// A box with these [`fragments_to_paint`], of which there is at least one. `outer` are the
    /// effects around it, and `perspective` is that of the direct box parent.
    #[must_use]
    pub fn broken(
        dom: &EcsDom,
        entity: Entity,
        style: &ComputedStyle,
        fragments: &[&FragmentNode],
        outer: &ColumnEffects,
        perspective: &Perspective,
    ) -> Self {
        // The walk checked the box parent once. Only the origin changes
        // between columns, never whether this parent supplies perspective.
        let parent = outer
            .boxes
            .last()
            .filter(|_| perspective.distance.is_some());
        let transformable = crate::helpers::transformable_box(dom, entity, style);
        let is_sliced = style.box_decoration_break == BoxDecorationBreak::Slice;
        let sliced = is_sliced.then(|| fragment_flow(dom, style, fragments));
        let of_fragment = |(i, node): (usize, &&FragmentNode)| {
            let perspective =
                parent.map_or(*perspective, |p| p.at(Some(node.fragmentainer)).perspective);
            let clip = overflow_clip(style, slice::padding_box(fragments, i, sliced));
            let effects = if transformable {
                FragmentEffects::new(style, node.border_box(), &perspective)
            } else {
                FragmentEffects::identity()
            };
            FragmentEffects { clip, ..effects }
        };
        Self {
            entity,
            container: fragments.first().map(|node| node.container),
            first_column: fragments.first().map_or(0, |node| node.fragmentainer),
            fragments: fragments.iter().enumerate().map(of_fragment).collect(),
        }
    }

    /// An open box, with the border box of its `LayoutBox`. Without one it has no effects.
    ///
    /// It is here because a block-level box inside an inline box stays in the line: its text
    /// can be in another column than its box, and its own transform and clip go with the text.
    /// Pass the border box and style only for transformable boxes (CSS Transforms 1
    /// #transformable-element). The clip is attached separately.
    #[must_use]
    pub fn open(
        entity: Entity,
        box_and_style: Option<(Rect, &ComputedStyle)>,
        perspective: &Perspective,
    ) -> Self {
        Self {
            entity,
            container: None,
            first_column: 0,
            fragments: vec![box_and_style
                .map_or_else(FragmentEffects::identity, |(border_box, style)| {
                    FragmentEffects::new(style, border_box, perspective)
                })],
        }
    }

    #[must_use]
    pub fn entity(&self) -> Entity {
        self.entity
    }

    /// Clip the content of an open box.
    #[must_use]
    pub fn clipped(mut self, clip: Option<Rect>) -> Self {
        self.fragments[0].clip = clip;
        self
    }

    /// The matrix of the fragment with this index.
    #[must_use]
    pub fn matrix(&self, index: usize) -> Option<[f64; 6]> {
        self.fragments[index].matrix
    }

    /// If `point` is in the border box of one of these fragments, each under its matrix and
    /// the clips in its column: the point in the coordinates of that border box.
    /// `outer` are the effects around the box, and `outside` is the matrix around those.
    #[must_use]
    pub fn hit_point(
        &self,
        fragments: &[&FragmentNode],
        outer: &ColumnEffects,
        outside: [f64; 6],
        point: Point,
    ) -> Option<Point> {
        let matrix = |column, own| {
            let around = if outer.is_empty() {
                outside
            } else {
                let part = outer.in_column(column)?;
                let is_cut = part.clips_without(outside, point).next().is_some();
                (!is_cut).then(|| part.matrix(outside))?
            };
            Some(mul_affine(around, own))
        };
        let mut pairs = fragments.iter().zip(&self.fragments);
        pairs.find_map(|(node, effects)| {
            let matrix = effects
                .matrix
                .and_then(|own| matrix(node.fragmentainer, own));
            point_in_drawn(&node.border_box(), matrix?, point)
        })
    }

    /// Whether the box turns or moves what is in it.
    #[must_use]
    pub fn transforms(&self) -> bool {
        self.fragments
            .iter()
            .any(|effects| !effects.matrix.is_some_and(|m| is_affine_identity(&m)))
    }

    fn is_any(&self) -> bool {
        self.transforms()
            || self
                .fragments
                .iter()
                .any(|effects| effects.clip.is_some() || effects.perspective.distance.is_some())
    }

    /// Those in this column, or the last ones if the box has none there.
    fn at(&self, column: Option<u32>) -> &FragmentEffects {
        elidex_ecs::column::fragment_in_column_or_last(&self.fragments, self.first_column, column)
    }
}

/// The effects of the broken boxes around the current box, outermost first, and of the open
/// boxes in the run of the innermost. All are broken by one container: what is in an unbroken
/// child is visited with an empty stack.
#[derive(Debug, Default)]
pub struct ColumnEffects {
    boxes: Vec<BoxEffects>,
}

/// The effects around a part.
#[derive(Debug)]
pub struct PartEffects {
    /// Outermost first. The key says of which fragment they are.
    pub boxes: Vec<((Entity, Option<u32>), FragmentEffects)>,
    /// Origin for the column of this part, even when it escapes the parent’s clip.
    perspective: Perspective,
    /// Whether the content of the part is to be asked for by itself
    /// ([`ColumnPlace::is_open`]).
    pub is_open: bool,
}

impl PartEffects {
    /// The walk already checked the direct parent. A column can change
    /// its perspective origin but cannot introduce another perspective.
    #[must_use]
    pub fn child_perspective(&self, parent: &Perspective) -> Perspective {
        if parent.distance.is_some() {
            self.perspective
        } else {
            *parent
        }
    }

    /// `outside` with the matrices of the boxes around the part.
    #[must_use]
    pub fn matrix(&self, outside: [f64; 6]) -> [f64; 6] {
        let matrices = self.boxes.iter().filter_map(|(_, effects)| effects.matrix);
        matrices.fold(outside, mul_affine)
    }

    /// The boxes around the part whose clip `point` is not in.
    pub fn clips_without(
        &self,
        outside: [f64; 6],
        point: Point,
    ) -> impl Iterator<Item = Entity> + '_ {
        let mut matrix = outside;
        self.boxes.iter().filter_map(move |((entity, _), effects)| {
            matrix = effects.matrix.map_or(matrix, |own| mul_affine(matrix, own));
            is_clipped_away(effects.clip, matrix, point).then_some(*entity)
        })
    }
}

impl ColumnEffects {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    /// Before the children of a broken or open box. `false` if that is not needed because
    /// there are no effects, around the box or its own: then there is nothing to pop.
    pub fn push(&mut self, effects: BoxEffects) -> bool {
        self.push_for_parts(effects, false)
    }

    /// Keep fragment identity for the painter even when no matrix or clip
    /// is needed (CSS Break 3 §5.5, opacity applied to each fragment).
    #[must_use]
    pub fn push_for_parts(&mut self, effects: BoxEffects, needs_parts: bool) -> bool {
        let is_needed = needs_parts || !self.is_empty() || effects.is_any();
        if is_needed {
            self.boxes.push(effects);
        }
        is_needed
    }

    pub fn pop(&mut self) {
        self.boxes.pop();
    }

    /// Whether the current box is an open one.
    #[must_use]
    pub fn in_open_box(&self) -> bool {
        self.boxes
            .last()
            .is_some_and(|effects| effects.container.is_none())
    }

    fn container(&self) -> Option<Entity> {
        self.boxes.first()?.container
    }

    /// Whether the same container breaks a box with these [`fragments_to_paint`]. Such a box is
    /// no part: each of its fragments is in another column.
    #[must_use]
    pub fn breaks(&self, fragments: &[&FragmentNode]) -> bool {
        let first = fragments.first();
        first.is_some_and(|node| Some(node.container) == self.container())
    }

    /// How a child of the current box is visited. `None` if nothing of it is seen. Else first
    /// the effects around it, if it is a part; if not, it is under what is around the current
    /// box, and what is in it is under these effects too. Then how it is in columns itself.
    #[must_use]
    pub fn of_child<'a>(
        &self,
        dom: &'a EcsDom,
        child: Entity,
    ) -> Option<(Option<PartEffects>, Option<InColumns<'a>>)> {
        // The only question for a box on a page without columns.
        if dom.fragment_tree().is_empty() {
            return Some((None, None));
        }
        let fragments = fragments_to_paint(dom, child);
        let is_part = !self.is_empty() && !self.breaks(&fragments);
        let broken = InColumns::broken(fragments);
        if !is_part {
            return Some((None, broken));
        }
        let part = self.of_part(dom, ColumnPart::Node(child))?;
        let open = part.is_open.then_some(InColumns::Open);
        Some((Some(part), broken.or(open)))
    }

    /// The effects around a part that is not broken itself. `None` if nothing of it is seen.
    #[must_use]
    pub fn of_part(&self, dom: &EcsDom, part: ColumnPart) -> Option<PartEffects> {
        let place = column_of(dom, part, self.container()?);
        // A broken box further in than the one that contains the part does not contain it.
        let around = place.map_or(0, |place| self.count_around(dom, place.block));
        self.collect(around, place.as_ref())
    }

    /// The effects around the fragment that a broken child of the current box has in `column`.
    #[must_use]
    pub fn in_column(&self, column: u32) -> Option<PartEffects> {
        let block = self.boxes.last()?.entity;
        let place = ColumnPlace {
            block,
            column,
            is_open: false,
        };
        self.collect(self.boxes.len(), Some(&place))
    }

    /// How many of the boxes contain `block`, itself one of them or a box between them.
    fn count_around(&self, dom: &EcsDom, block: Entity) -> usize {
        let mut current = Some(block);
        for _ in 0..MAX_ANCESTOR_DEPTH {
            let Some(entity) = current else { break };
            if let Some(index) = self.boxes.iter().position(|outer| outer.entity == entity) {
                return index + 1;
            }
            current = dom.flat_tree_parent(entity);
        }
        0
    }

    fn collect(&self, around: usize, place: Option<&ColumnPlace>) -> Option<PartEffects> {
        let mut out = PartEffects {
            boxes: Vec::new(),
            // CSS Transforms 2 §4.1.4 step 4.3. The direct parent can
            // be outside the containing chain of an absolute or fixed
            // child. A missing column record selects its last fragment.
            perspective: self
                .boxes
                .last()
                .map_or_else(Perspective::default, |parent| {
                    parent.at(place.map(|p| p.column)).perspective
                }),
            is_open: place.is_some_and(|place| place.is_open),
        };
        for (index, effects) in self.boxes.iter().enumerate() {
            let is_broken = effects.container.is_some();
            if is_broken && index >= around {
                continue;
            }
            let column = place.filter(|_| is_broken).map(|place| place.column);
            let at = effects.at(column);
            at.matrix?;
            out.boxes.push(((effects.entity, column), *at));
        }
        Some(out)
    }
}
