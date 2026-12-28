//! CSS positioned layout (relative, absolute, fixed).
//!
//! Implements CSS 2.1 §9.3 (relative), §10.3.7/§10.6.4 (absolute constraint
//! equations), §9.9.1 (stacking context rules), and CSS Writing Modes L3
//! writing-mode-aware constraint equation axis mapping.

#[cfg(test)]
#[allow(unused_must_use)]
mod tests;

mod column;
mod constraints;
mod layout;

use std::collections::HashMap;

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{
    ComputedStyle, Dimension, Display, Point, Position, Vector, WritingModeContext,
};

#[cfg(test)]
pub(crate) use crate::LayoutInput;
#[cfg(test)]
pub(crate) use elidex_plugin::Rect;

use crate::{sanitize, try_get_style, MAX_LAYOUT_DEPTH};

pub use column::{column_of, prepare_parents_in_columns, ColumnPart, ColumnPlace};
pub(crate) use layout::descendant_shift;
pub use layout::{
    containing_box_of, layout_absolutely_positioned, layout_positioned_children,
    lays_out_fixed_descendants, nodes_inside_containing_box,
};

// Re-export constraint types for tests.
#[cfg(test)]
pub(crate) use constraints::{
    resolve_block_axis, resolve_inline_axis, BlockAxisProps, InlineAxisProps,
};

// ---------------------------------------------------------------------------
// Offset resolution
// ---------------------------------------------------------------------------

/// Resolve a CSS offset (top/right/bottom/left) against containing block dimension.
///
/// Returns `None` for `Dimension::Auto`.
/// CSS 2.1 §8.3: percentage against indefinite CB dimension → treat as auto.
/// A definite 0px CB dimension correctly resolves to 0.
#[must_use]
pub fn resolve_offset(dim: &Dimension, containing: f32) -> Option<f32> {
    dim.used_value((containing >= 0. && containing.is_finite()).then_some(containing))
        .map(sanitize)
}

/// Returns `true` if the element is absolutely positioned (absolute or fixed).
#[must_use]
pub fn is_absolutely_positioned(style: &ComputedStyle) -> bool {
    matches!(style.position, Position::Absolute | Position::Fixed)
}

/// Whether this box owns the positioned descendants collected below it.
/// Replaced boxes have no participating descendants. CSS Transforms 1
/// #transformable-element excludes ordinary inline boxes and table columns.
#[must_use]
pub fn owns_positioned_descendants(style: &ComputedStyle) -> bool {
    !matches!(
        style.display,
        Display::None
            | Display::Contents
            | Display::Inline
            | Display::TableColumn
            | Display::TableColumnGroup
    ) && (style.position != Position::Static || style.has_transform)
}

/// Build a static-position map for absolutely positioned children.
///
/// Records `content_origin` — the container's content-area origin — as the
/// hypothetical static position for each abspos child.  Used by flex, grid,
/// and table layouts that skip abspos children during item collection.
#[must_use]
pub fn collect_abspos_static_positions(
    dom: &EcsDom,
    children: &[Entity],
    content_origin: Point,
) -> HashMap<Entity, Point> {
    let mut map = HashMap::new();
    for &child in children {
        if try_get_style(dom, child).is_some_and(|s| is_absolutely_positioned(&s)) {
            map.insert(child, content_origin);
        }
    }
    map
}

// ---------------------------------------------------------------------------
// Relative positioning
// ---------------------------------------------------------------------------

/// Apply relative positioning offsets to a `LayoutBox`.
///
/// CSS Writing Modes L3 §4.3 maps the constraint rules to logical axes:
/// - Inline axis: inline-start wins over inline-end (direction-dependent in physical)
/// - Block axis: block-start wins over block-end
///
/// In horizontal-tb LTR: left wins over right, top wins over bottom (CSS 2.1 behavior).
/// In horizontal-tb RTL: right wins over left, top wins over bottom.
/// In vertical-rl LTR: top wins over bottom (inline), right wins over left (block).
/// In vertical-lr LTR: top wins over bottom (inline), left wins over right (block).
pub fn apply_relative_offset(
    lb: &mut elidex_plugin::LayoutBox,
    style: &ComputedStyle,
    containing_width: Option<f32>,
    containing_height: Option<f32>,
) {
    let wm = WritingModeContext::new(style.writing_mode, style.direction);

    // The formatter's available space can differ from the containing
    // block's percentage basis, notably in vertical columns.
    let left = style.left.used_value(containing_width);
    let right = style.right.used_value(containing_width);
    let top = style.top.used_value(containing_height);
    let bottom = style.bottom.used_value(containing_height);

    if wm.is_horizontal() {
        // Inline axis = horizontal: direction determines winner.
        let dx = match (left, right) {
            (Some(l), Some(r)) => {
                if wm.is_inline_reversed() {
                    -r // RTL: right (inline-start) wins
                } else {
                    l // LTR: left (inline-start) wins
                }
            }
            (Some(l), None) => l,
            (None, Some(r)) => -r,
            (None, None) => 0.0,
        };
        // Block axis = vertical: block-start (top) always wins.
        let dy = match (top, bottom) {
            (Some(t), _) => t,
            (None, Some(b)) => -b,
            (None, None) => 0.0,
        };
        lb.content.origin += Vector::new(dx, dy);
    } else {
        // Vertical writing mode: inline axis = vertical, block axis = horizontal.
        // Inline axis (top/bottom): direction determines winner.
        let dy = match (top, bottom) {
            (Some(t), Some(b)) => {
                if wm.is_inline_reversed() {
                    -b // RTL: bottom (inline-start) wins
                } else {
                    t // LTR: top (inline-start) wins
                }
            }
            (Some(t), None) => t,
            (None, Some(b)) => -b,
            (None, None) => 0.0,
        };
        // Block axis (left/right): block-start wins.
        // vertical-rl: block-start = right; vertical-lr: block-start = left.
        let dx = match (left, right) {
            (Some(l), Some(r)) => {
                if wm.is_block_reversed() {
                    -r // vertical-rl: right (block-start) wins
                } else {
                    l // vertical-lr: left (block-start) wins
                }
            }
            (Some(l), None) => l,
            (None, Some(r)) => -r,
            (None, None) => 0.0,
        };
        lb.content.origin += Vector::new(dx, dy);
    }
}

// ---------------------------------------------------------------------------
// Collecting positioned descendants
// ---------------------------------------------------------------------------

/// Walk descendants of `entity` to collect absolutely positioned elements
/// whose containing block is `entity` (no closer positioned ancestor between).
/// Fixed elements are collected separately (their CB is viewport).
/// Stops descending into positioned descendants (they own their own abs children).
pub fn collect_positioned_descendants(dom: &EcsDom, entity: Entity) -> (Vec<Entity>, Vec<Entity>) {
    let mut abs = Vec::new();
    let mut fixed = Vec::new();
    collect_inner(dom, entity, &mut abs, &mut fixed, 0);
    (abs, fixed)
}

/// Direct flat-tree edges (CSS Shadow 1 §4.1) for positioned layout and paint.
/// CSS Pseudo 4 §4.1 places the generated pair around the actual content.
pub fn positioned_children(dom: &EcsDom, parent: Entity) -> impl Iterator<Item = Entity> + '_ {
    children_with_generated(dom, parent, |_| true)
}

// A stacking context only restores positioned siblings. Adding in-flow
// generated boxes to its ordinary inline runs belongs to BX-3.
pub(crate) fn children_with_generated(
    dom: &EcsDom,
    parent: Entity,
    include: impl Fn(Entity) -> bool,
) -> impl Iterator<Item = Entity> + '_ {
    use elidex_ecs::PseudoElementMarker::{self, After, Before};

    let mut physical = dom.children_iter(parent);
    let mut projected = dom.projected_children(parent);
    // Ordinary and fallback children stream directly. Only a projection
    // consumes the physical iterator here to recover generated siblings.
    if let Some(children) = &mut projected {
        // BX-3 removes this branch together with the marker.
        for child in physical.by_ref() {
            if let Ok(marker) = dom.world().get::<&PseudoElementMarker>(child) {
                if !include(child) {
                    continue;
                }
                match *marker {
                    Before => children.insert(0, child),
                    After => children.push(child),
                }
            }
        }
    }
    physical.chain(projected.into_iter().flatten())
}

fn collect_inner(
    dom: &EcsDom,
    parent: Entity,
    abs: &mut Vec<Entity>,
    fixed: &mut Vec<Entity>,
    depth: u32,
) {
    if depth >= MAX_LAYOUT_DEPTH || crate::helpers::is_replaced(dom, parent) {
        return;
    }
    for child in positioned_children(dom, parent) {
        let Some(style) = try_get_style(dom, child) else {
            // Text node — continue to next sibling.
            continue;
        };
        if style.display == Display::None {
            continue;
        }
        // CSS Display 3 §2.5: only the descendants generate boxes.
        if style.display == Display::Contents {
            collect_inner(dom, child, abs, fixed, depth + 1);
            continue;
        }
        match style.position {
            Position::Absolute => abs.push(child),
            Position::Fixed => fixed.push(child),
            Position::Relative | Position::Sticky | Position::Static => {
                if !owns_positioned_descendants(&style) {
                    collect_inner(dom, child, abs, fixed, depth + 1);
                }
            }
        }
    }
}
