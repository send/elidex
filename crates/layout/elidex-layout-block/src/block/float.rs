//! CSS float layout context (CSS 2.1 §9.5).
//!
//! Tracks placed floats (left/right) and provides placement and clearance
//! utilities for content flowing around floats.

use std::cell::RefCell;

use elidex_plugin::{Clear, Float, Point, Rect};

use crate::FIT_SLACK;

/// A placed float stored as a `Rect` in **abstract** coordinates.
///
/// `FloatContext` itself is axis-agnostic: it treats its `containing_width`
/// as the inline-axis size and `y` positions as block-axis positions, measured
/// from the content start of the box that owns the context.
/// Callers (see `layout_float` in `children.rs`) are responsible for
/// mapping between physical and logical coordinates based on writing mode.
/// This means `float: left` = inline-start and `float: right` = inline-end
/// regardless of writing mode (CSS Writing Modes L3 §3.3).
type PlacedFloat = Rect;

/// Extension helpers for `PlacedFloat`.
trait PlacedFloatExt {
    /// Returns `true` if this float overlaps the vertical span `[y, y+height)`.
    fn overlaps_span(&self, y: f32, height: f32) -> bool;
}

impl PlacedFloatExt for PlacedFloat {
    fn overlaps_span(&self, y: f32, height: f32) -> bool {
        self.bottom() > y && self.origin.y < y + height
    }
}

/// Tracks placed floats within a block formatting context.
#[derive(Clone, Debug, Default)]
pub struct FloatContext {
    /// Inline-start (left in LTR, top in vertical) floated elements.
    left_floats: Vec<PlacedFloat>,
    /// Inline-end (right in LTR, bottom in vertical) floated elements.
    right_floats: Vec<PlacedFloat>,
    /// Inline-axis size of the containing block.
    containing_width: f32,
}

impl FloatContext {
    /// Create a new float context for the given containing block width.
    pub fn new(containing_width: f32) -> Self {
        Self {
            left_floats: Vec::new(),
            right_floats: Vec::new(),
            containing_width,
        }
    }

    /// Returns `true` if there are any active floats.
    #[cfg(test)]
    fn has_floats(&self) -> bool {
        !self.left_floats.is_empty() || !self.right_floats.is_empty()
    }

    /// Place a float and return its margin-box position.
    ///
    /// The float is placed at or below `cursor_y`, on the left or right edge
    /// of its containing block, avoiding overlap with existing floats.
    ///
    /// The returned `y` is, like `cursor_y`, a distance from the content start
    /// of the box that owns this context.
    /// The horizontal position (`x`) is relative to the containing block's
    /// content edge.
    pub fn place_float(
        &mut self,
        float_side: Float,
        margin_box_width: f32,
        margin_box_height: f32,
        cursor_y: f32,
    ) -> Point {
        // Find the lowest Y at which the float can fit without overlapping
        // existing floats on the same side.
        let mut y = cursor_y;

        // Drop below floats until the new float fits horizontally.
        loop {
            let (left_used, right_used) = self.used_width_at(y, margin_box_height);
            let available = self.containing_width - left_used - right_used;

            if margin_box_width <= available + FIT_SLACK {
                break;
            }

            // Float doesn't fit — drop below the shallowest float at this Y.
            let next_y = self.next_clear_y(y, margin_box_height);
            if next_y <= y {
                break; // No more floats to clear
            }
            y = next_y;
        }

        let (left_used, right_used) = self.used_width_at(y, margin_box_height);

        let available = self.containing_width - left_used - right_used;

        let x = match float_side {
            Float::Left => left_used,
            // CSS 2.1 §9.5.1 rule 3: right float's right edge must not be to
            // the right of the containing block, and must not overlap existing
            // right floats. Also must not be to the left of any left float.
            //
            // If the float is wider than the available space, we still align
            // its right edge with the containing block (which can yield a
            // negative x) instead of clamping to `left_used`.
            Float::Right => {
                let base_x = self.containing_width - right_used - margin_box_width;
                if margin_box_width <= available + FIT_SLACK {
                    base_x.max(left_used)
                } else {
                    base_x
                }
            }
            Float::None => return Point::new(0.0, y), // shouldn't happen
        };

        let placed = Rect::new(x, y, margin_box_width, margin_box_height);

        match float_side {
            Float::Left => self.left_floats.push(placed),
            Float::Right => self.right_floats.push(placed),
            Float::None => {}
        }

        Point::new(x, y)
    }

    /// Compute the Y position needed to clear past floats.
    ///
    /// Returns the Y below the relevant floats based on the `clear` value.
    pub fn clear_y(&self, clear: Clear, cursor_y: f32) -> f32 {
        let max_bottom =
            |floats: &[PlacedFloat]| floats.iter().map(Rect::bottom).fold(cursor_y, f32::max);
        match clear {
            Clear::None => cursor_y,
            Clear::Left => max_bottom(&self.left_floats),
            Clear::Right => max_bottom(&self.right_floats),
            Clear::Both => max_bottom(&self.left_floats).max(max_bottom(&self.right_floats)),
        }
    }

    /// Get the total horizontal space used by floats at vertical position `y`
    /// over a span of `height`.
    ///
    /// Returns `(left_used, right_used)`.
    fn used_width_at(&self, y: f32, height: f32) -> (f32, f32) {
        let left_used = self
            .left_floats
            .iter()
            .filter(|f| f.overlaps_span(y, height))
            .map(Rect::right)
            .fold(0.0_f32, f32::max);

        let right_used = self
            .right_floats
            .iter()
            .filter(|f| f.overlaps_span(y, height))
            .map(|f| self.containing_width - f.origin.x)
            .fold(0.0_f32, f32::max);

        (left_used, right_used)
    }

    /// Find the next Y coordinate where a float clears (lowest bottom of
    /// the shallowest float that overlaps the vertical span `[y, y+height)`).
    ///
    /// Uses the same overlap condition as `used_width_at()` so that
    /// `place_float()` correctly drops below floats that start within
    /// the new float's height span, not just at or above `y`.
    fn next_clear_y(&self, y: f32, height: f32) -> f32 {
        let mut min_bottom = f32::MAX;
        for f in self.left_floats.iter().chain(self.right_floats.iter()) {
            if f.overlaps_span(y, height) {
                min_bottom = min_bottom.min(f.bottom());
            }
        }
        if min_bottom == f32::MAX {
            y
        } else {
            min_bottom
        }
    }

    /// The number of floats on each side.
    fn counts(&self) -> (usize, usize) {
        (self.left_floats.len(), self.right_floats.len())
    }

    /// Get the bottom edge of all floats (for containing block height), or 0
    /// when every float ends above the content start.
    pub fn float_bottom(&self) -> f32 {
        self.clear_y(Clear::Both, 0.0)
    }
}

/// The floats of the nearest block formatting context, seen from a box inside it.
///
/// The context measures from the content start of the box that owns it, and each box in it
/// measures from its own. `start` is the distance between the two, so neither depends on
/// where the formatting context is in the document.
#[derive(Clone, Copy, Debug)]
pub struct FloatFrame<'a> {
    ctx: &'a RefCell<FloatContext>,
    /// This box's start, as a block-axis distance from the content start of the box that
    /// owns `ctx`. One number is enough: a box with another block axis than its parent has
    /// its own context (`establishes_bfc`).
    start: f32,
}

impl<'a> FloatFrame<'a> {
    /// The frame of the box that owns `ctx`.
    pub(super) fn new(ctx: &'a RefCell<FloatContext>) -> Self {
        Self { ctx, start: 0.0 }
    }

    /// The frame of a box that starts `block` after this one on the block axis.
    pub(super) fn moved_by(self, block: f32) -> Self {
        Self {
            start: self.start + block,
            ..self
        }
    }

    /// Where a box at `cursor` goes to clear the floats, or `None` if it is already past
    /// them (CSS 2 §9.5.2). Without clearance there is no new cursor: one computed through
    /// `start` would be rounded.
    pub(super) fn clear(self, clear: Clear, cursor: f32) -> Option<f32> {
        let hypothetical = self.start + cursor;
        let cleared = self.ctx.borrow().clear_y(clear, hypothetical);
        (cleared > hypothetical).then_some(cleared - self.start)
    }

    /// Place a float whose margin box has the size `inline` by `block`, at or below `cursor`
    /// (CSS 2 §9.5.1). Returns the inline and block position of its margin box; the block
    /// position is, like `cursor`, a distance from this box's start.
    pub(super) fn place(self, side: Float, inline: f32, block: f32, cursor: f32) -> Point {
        let placed = self
            .ctx
            .borrow_mut()
            .place_float(side, inline, block, self.start + cursor);
        Point::new(placed.x, placed.y - self.start)
    }

    /// How many floats there are now, for [`FloatFrame::forget_after`].
    pub(super) fn counts(self) -> (usize, usize) {
        self.ctx.borrow().counts()
    }

    /// Remove the floats placed since `counts`: a break before them puts them in the next
    /// fragment.
    pub(super) fn forget_after(self, (left, right): (usize, usize)) {
        let mut ctx = self.ctx.borrow_mut();
        ctx.left_floats.truncate(left);
        ctx.right_floats.truncate(right);
    }

    /// The end of the lowest float, from the content start of the box that owns the context.
    /// Only that box grows to include it (CSS 2 §10.6.7), so only its frame is asked.
    pub(super) fn bottom(self) -> f32 {
        self.ctx.borrow().float_bottom()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_context() {
        let ctx = FloatContext::new(800.0);
        assert!(!ctx.has_floats());
        assert_eq!(ctx.float_bottom(), 0.0);
    }

    #[test]
    fn place_left_float() {
        let mut ctx = FloatContext::new(800.0);
        let pos = ctx.place_float(Float::Left, 200.0, 100.0, 0.0);
        assert_eq!(pos.x, 0.0);
        assert_eq!(pos.y, 0.0);
        assert!(ctx.has_floats());
        assert_eq!(ctx.float_bottom(), 100.0);
    }

    #[test]
    fn place_right_float() {
        let mut ctx = FloatContext::new(800.0);
        let pos = ctx.place_float(Float::Right, 200.0, 100.0, 0.0);
        assert_eq!(pos.x, 600.0); // 800 - 200
        assert_eq!(pos.y, 0.0);
    }

    #[test]
    fn left_floats_stack_horizontally() {
        let mut ctx = FloatContext::new(800.0);
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0);
        let pos = ctx.place_float(Float::Left, 200.0, 100.0, 0.0);
        assert_eq!(pos.x, 200.0); // next to the first float
        assert_eq!(pos.y, 0.0);
    }

    #[test]
    fn right_floats_stack_horizontally() {
        // CSS 2.1 §9.5.1 rule 3: right floats must not overlap.
        let mut ctx = FloatContext::new(800.0);
        let pos1 = ctx.place_float(Float::Right, 200.0, 100.0, 0.0);
        assert_eq!(pos1.x, 600.0); // 800 - 200
        let pos2 = ctx.place_float(Float::Right, 200.0, 100.0, 0.0);
        assert_eq!(pos2.x, 400.0); // 800 - 200 - 200
    }

    #[test]
    fn clear_left() {
        let mut ctx = FloatContext::new(800.0);
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0);
        let y = ctx.clear_y(Clear::Left, 0.0);
        assert_eq!(y, 100.0);
    }

    #[test]
    fn clear_right() {
        let mut ctx = FloatContext::new(800.0);
        ctx.place_float(Float::Right, 200.0, 150.0, 0.0);
        let y = ctx.clear_y(Clear::Right, 0.0);
        assert_eq!(y, 150.0);
    }

    #[test]
    fn clear_both() {
        let mut ctx = FloatContext::new(800.0);
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0);
        ctx.place_float(Float::Right, 200.0, 150.0, 0.0);
        let y = ctx.clear_y(Clear::Both, 0.0);
        assert_eq!(y, 150.0);
    }

    #[test]
    fn clear_none_unchanged() {
        let mut ctx = FloatContext::new(800.0);
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0);
        let y = ctx.clear_y(Clear::None, 50.0);
        assert_eq!(y, 50.0);
    }

    #[test]
    fn float_drops_when_no_space() {
        let mut ctx = FloatContext::new(400.0);
        ctx.place_float(Float::Left, 250.0, 100.0, 0.0);
        // Second float doesn't fit beside the first (250 + 250 > 400).
        let pos = ctx.place_float(Float::Left, 250.0, 100.0, 0.0);
        assert_eq!(pos.y, 100.0); // Drops below the first float
    }

    #[test]
    fn a_float_fits_in_a_room_up_to_the_slack_too_narrow() {
        for side in [Float::Left, Float::Right] {
            for (missing, y) in [(1.0 / 64.0, 0.0), (1.25 / 64.0, 100.0)] {
                let mut ctx = FloatContext::new(800.0);
                ctx.place_float(side, 700.0, 100.0, 0.0);
                let pos = ctx.place_float(side, 100.0 + missing, 100.0, 0.0);
                assert_eq!(pos.y, y, "{side:?}, {missing} missing");
            }
        }
    }

    #[test]
    fn float_drops_below_when_width_exhausted() {
        // Left float fills entire width. A second float must drop below it
        // instead of being stuck at y=0 (tests that the loop doesn't break
        // early on negative available width).
        let mut ctx = FloatContext::new(400.0);
        ctx.place_float(Float::Left, 400.0, 80.0, 0.0);
        // Second float can't fit at y=0 (available=0), drops below.
        let pos = ctx.place_float(Float::Left, 100.0, 50.0, 0.0);
        assert_eq!(pos.y, 80.0);
    }

    #[test]
    fn oversized_right_float_allows_negative_x() {
        // A right float wider than the containing block should have its
        // right edge aligned with the containing block (negative x),
        // not clamped to left_used = 0.
        let mut ctx = FloatContext::new(200.0);
        let pos = ctx.place_float(Float::Right, 300.0, 50.0, 0.0);
        assert_eq!(pos.x, -100.0); // 200 - 0 - 300 = -100
    }

    #[test]
    fn float_bottom_with_multiple() {
        let mut ctx = FloatContext::new(800.0);
        ctx.place_float(Float::Left, 200.0, 80.0, 0.0);
        ctx.place_float(Float::Left, 200.0, 120.0, 0.0);
        ctx.place_float(Float::Right, 200.0, 100.0, 50.0);
        assert_eq!(ctx.float_bottom(), 150.0); // max(80, 120, 50+100)
    }
}
