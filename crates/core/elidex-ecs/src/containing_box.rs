//! Which box contains an absolutely positioned one (CSS Position 3 §2.1).

use elidex_plugin::transform_math::Perspective;
use elidex_plugin::{ComputedStyle, Display, Position};

use crate::column::{BoxTree, InlineControl};
use crate::{EcsDom, Entity, MAX_ANCESTOR_DEPTH};

/// The parent of a node reached through composed children, after flattening
/// boxless ancestors (CSS Shadow 1 §4.1, CSS Display 3 §2.5). Like
/// [`EcsDom::parent_of_reached_child`], this assumes the walk verified membership.
#[must_use]
pub fn box_parent_of_reached_child(dom: &EcsDom, mut node: Entity) -> Option<Entity> {
    for _ in 0..MAX_ANCESTOR_DEPTH {
        node = dom.parent_of_reached_child(node)?;
        if !dom
            .world()
            .get::<&ComputedStyle>(node)
            .is_ok_and(|s| s.display == Display::Contents)
        {
            return Some(node);
        }
    }
    None
}

/// CSS Transforms 2 §4.1.4 step 4.3 uses the parent element's perspective.
/// A box can be painted in an ancestor's stacking context. A perspective
/// itself creates a stacking context (§8), so it cannot be skipped on
/// the way to that ancestor. Keep the origin resolved for this fragment.
#[must_use]
pub fn perspective_for_child(
    dom: &EcsDom,
    source: Entity,
    child: Entity,
    perspective: Perspective,
) -> Perspective {
    if perspective.distance.is_some() && box_parent_of_reached_child(dom, child) != Some(source) {
        Perspective::default()
    } else {
        perspective
    }
}

/// CSS Transforms 1 #transformable-element for boxes in the CSS box model.
/// An inline image, canvas, frame or widget can be an atomic box even
/// when its computed display is inline. Only ask about those for inline.
#[must_use]
pub fn is_transformable(display: Display, atomic_inline: impl FnOnce() -> bool) -> bool {
    match display {
        Display::None | Display::Contents | Display::TableColumn | Display::TableColumnGroup => {
            false
        }
        Display::Inline => atomic_inline(),
        _ => true,
    }
}

/// Inverse of `positioned_children` of elidex-layout-block up to the document (CSS Shadow 1 §4.1).
/// Only generated siblings stop using their physical parent in BX-3.
/// Not `box_parent_of_reached_child`: that assumes a node that a walk has reached, and a later
/// reader, as of a rectangle, can ask for any node.
fn nodes_around(dom: &EcsDom, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
    parents(dom, entity).take_while(|&node| !dom.is_document_root(node))
}

/// [`nodes_around`] and then the document, if `entity` is in it.
fn parents(dom: &EcsDom, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
    let parent = |node| {
        dom.current_assigned_slot(node, false).or_else(|| {
            let physical = dom.get_parent(node)?;
            Some(dom.shadow_host(physical).unwrap_or(physical))
        })
    };
    std::iter::successors(parent(entity), move |&node| parent(node)).take(MAX_ANCESTOR_DEPTH)
}

impl<C: InlineControl> BoxTree<C> {
    /// CSS Transforms 1 #transformable-element, including atomic inline controls.
    #[must_use]
    pub fn transformable_box(dom: &EcsDom, node: Entity, style: &ComputedStyle) -> bool {
        is_transformable(style.display, || Self::is_atomic_inline_element(dom, node))
    }

    /// Layout still skips positioned inline boxes without a transform
    /// (#11-relative-inline-absolute-containing-block). A transformed inline
    /// button contains both absolute and fixed children (HTML §15.5.3).
    #[must_use]
    pub fn owns_positioned_descendants(dom: &EcsDom, node: Entity, style: &ComputedStyle) -> bool {
        (style.has_transform
            || (style.position != Position::Static && style.display != Display::Inline))
            && Self::transformable_box(dom, node, style)
    }

    /// Whether this owner contains a box with this position (CSS Transforms 1 §2).
    #[must_use]
    pub fn contains_position(
        dom: &EcsDom,
        node: Entity,
        owner: &ComputedStyle,
        position: Position,
    ) -> bool {
        position != Position::Fixed
            || (owner.has_transform && Self::transformable_box(dom, node, owner))
    }

    /// The box that contains this absolutely positioned box; `None` for the viewport and the
    /// initial containing block. It is for readers after layout. It goes up the flat tree: an
    /// absolute box is in the first owner of positioned descendants, a fixed one in the first that
    /// is also transformed. Layout uses the same box, but for a fixed box in a positioned box
    /// without a transform: layout places that one against the viewport, also if a box further out
    /// is transformed (`#11-fixed-box-in-positioned-box-ignores-outer-transform`).
    #[must_use]
    pub fn containing_box_of(dom: &EcsDom, entity: Entity) -> Option<Entity> {
        let position = dom.world().get::<&ComputedStyle>(entity).ok()?.position;
        Self::containing_box_around(dom, entity, position)
    }

    /// The nodes around `entity`, inside out, that are inside the box of [`Self::containing_box_of`], if
    /// `entity` has this `position`. It goes up only as far as it is read.
    pub fn nodes_inside_containing_box(
        dom: &EcsDom,
        entity: Entity,
        position: Position,
    ) -> impl Iterator<Item = Entity> + '_ {
        nodes_around(dom, entity).take_while(move |&node| !Self::contains_box(dom, node, position))
    }

    /// The nearest box around `entity`, not itself, that contains a box with this `position`.
    #[must_use]
    pub fn containing_box_around(
        dom: &EcsDom,
        entity: Entity,
        position: Position,
    ) -> Option<Entity> {
        nodes_around(dom, entity).find(|&node| Self::contains_box(dom, node, position))
    }

    /// What contains the box of `entity`, inside out: the clips and scroll offsets of these nodes,
    /// and of no others, apply to it (CSS 2 §11.1.1). An absolute or fixed box goes on at its
    /// containing box, every other one at the node around it; `display: contents` has no box that a
    /// `position` could move. The last is the document, but not for a box that is fixed to the
    /// viewport, or in one.
    pub fn containing_nodes(dom: &EcsDom, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
        let outward = move |node| {
            let style = dom.world().get::<&ComputedStyle>(node).ok();
            let style = style.filter(|style| style.display != Display::Contents);
            let position = style.map_or(Position::Static, |style| style.position);
            match position {
                Position::Fixed => Self::containing_box_around(dom, node, position),
                Position::Absolute => Self::containing_box_around(dom, node, position)
                    .or_else(|| parents(dom, node).find(|&node| dom.is_document_root(node))),
                _ => parents(dom, node).next(),
            }
        };
        std::iter::successors(outward(entity), move |&node| outward(node)).take(MAX_ANCESTOR_DEPTH)
    }

    /// Whether the box of `node` contains a box with this `position` further in.
    fn contains_box(dom: &EcsDom, node: Entity, position: Position) -> bool {
        let style = dom.world().get::<&ComputedStyle>(node);
        style.is_ok_and(|style| {
            Self::contains_position(dom, node, &style, position)
                && (Self::owns_positioned_descendants(dom, node, &style)
                    || dom.get_parent(node).is_none())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Control;
    impl InlineControl for Control {
        fn is_atomic_inline(&self) -> bool {
            true
        }
    }
    #[test]
    fn table_columns_never_apply_transforms_or_contain_fixed_boxes() {
        let mut dom = EcsDom::new();
        let node = dom.create_document_root();
        for display in [Display::TableColumn, Display::TableColumnGroup] {
            let style = ComputedStyle {
                display,
                has_transform: true,
                ..Default::default()
            };
            assert!(!is_transformable(display, || true));
            assert!(!BoxTree::<Control>::owns_positioned_descendants(
                &dom, node, &style
            ));
            assert!(!BoxTree::<Control>::contains_position(
                &dom,
                node,
                &style,
                Position::Fixed
            ));
        }
        assert!(is_transformable(Display::TableCell, || false));
    }
}
