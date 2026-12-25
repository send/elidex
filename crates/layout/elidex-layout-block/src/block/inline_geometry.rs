//! The inline size and the margins of a box (CSS 2 §10.3.3, §10.3.4, §10.4): one rule for
//! every formatter.

use elidex_plugin::{ComputedStyle, EdgeSizes};

use super::{is_block_level, AxisSizing};
use crate::{ItemContext, LayoutInput};

/// What [`inline_geometry`] answers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InlineGeometry {
    /// Content-box size on the box's own inline axis.
    pub size: f32,
    /// The used margins, all four physical sides.
    pub margin: EdgeSizes,
    /// Whether the box is a block-level box in normal flow whose inline axis is that of its
    /// containing block: the one kind of box whose `auto` size fills the space and whose
    /// margins solve the equation of CSS 2 §10.3.3. For any other box an `auto` `size` is only
    /// the space that was offered.
    pub in_block_flow: bool,
}

/// The used inline size and margins of the box with `style`, laid out with `input`.
///
/// `pb` is the box's inline padding and border, none for a table with collapsed borders.
/// `solved` is a size the formatter worked out by another rule, with the limits already in it:
/// that of a replaced box (CSS 2 §10.3.4).
///
/// The size is on the box's own inline axis. Which margin gives way, and on which axis, is the
/// containing block's writing mode and direction (CSS Writing Modes 4 §7.1, §7.3).
#[must_use]
#[allow(clippy::float_cmp)] // A size nothing changed has the same bits.
pub fn inline_geometry(
    style: &ComputedStyle,
    input: &LayoutInput<'_>,
    pb: f32,
    solved: Option<f32>,
) -> InlineGeometry {
    let horizontal = style.writing_mode.is_horizontal();
    let assigned = input.assigned;
    let mut margin = assigned.resolved_margins(style, input.basis.inline().unwrap_or(0.0));
    let space = if horizontal {
        input.containing.width
    } else {
        input.available_height().unwrap_or(input.containing.width)
    };
    // The margins at the left or top, and at the right or bottom.
    let (low, high) = if horizontal {
        (margin.left, margin.right)
    } else {
        (margin.top, margin.bottom)
    };

    // An `auto` size that nothing changed fills the space: the equation of §10.3.3 holds
    // with the margins as they are.
    let mut fills = false;
    let size = solved
        .or_else(|| assigned.axis(horizontal).used)
        .unwrap_or_else(|| {
            let axis = AxisSizing::for_box(style, assigned, horizontal);
            let reference = if horizontal {
                input.basis.size.width
            } else {
                input.basis.size.height
            };
            let specified = axis.specified(reference, pb);
            let auto = space - low - high - pb;
            let size = axis.constrained(specified.unwrap_or(auto.max(0.0)), reference, pb);
            fills = specified.is_none() && size == auto;
            size
        });

    let (low_assigned, high_assigned, low_style, high_style) = if horizontal {
        (
            assigned.margin.left,
            assigned.margin.right,
            &style.margin_left,
            &style.margin_right,
        )
    } else {
        (
            assigned.margin.top,
            assigned.margin.bottom,
            &style.margin_top,
            &style.margin_bottom,
        )
    };
    let in_block_flow = is_block_level(style.display)
        && matches!(
            input.item_context,
            ItemContext::NormalFlow | ItemContext::TableCellMeasure
        )
        && horizontal == input.basis.flow.is_horizontal()
        && !(low_assigned.is_some() && high_assigned.is_some());
    if !in_block_flow || fills {
        return InlineGeometry {
            size,
            margin,
            in_block_flow,
        };
    }

    // CSS 2 §10.3.3. An `auto` margin is 0 in `low` and `high`, and stays 0 if the rest does
    // not fit.
    let room = space - size - pb;
    let free = room - low - high;
    let takes_free = |assigned: Option<f32>, auto| assigned.is_none() && auto && free >= 0.0;
    let (low, high) = match (
        takes_free(low_assigned, low_style.is_auto()),
        takes_free(high_assigned, high_style.is_auto()),
    ) {
        (true, true) => (free / 2.0, free / 2.0),
        (true, false) => (free, high),
        (false, true) => (low, free),
        // Over-constrained: the margin on the end side of the containing block gives way.
        (false, false) if input.basis.flow.is_inline_reversed() => (room - high, high),
        (false, false) => (low, room - low),
    };
    if horizontal {
        (margin.left, margin.right) = (low, high);
    } else {
        (margin.top, margin.bottom) = (low, high);
    }
    InlineGeometry {
        size,
        margin,
        in_block_flow,
    }
}
