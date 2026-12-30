//! CSS float layout context (CSS 2.1 §9.5).
//!
//! Tracks placed floats (left/right) and provides placement and clearance
//! utilities for content flowing around floats.

use std::cell::RefCell;

use elidex_plugin::{Clear, Float, Point, Rect};

use crate::FIT_SLACK;

/// A placed float stored as a `Rect` in **abstract** coordinates.
///
/// `FloatContext` itself is axis-agnostic: `x` positions are inline-axis positions and `y`
/// positions block-axis positions, both measured from the content start of the box that owns
/// the context.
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
}

impl FloatContext {
    /// Returns `true` if there are any active floats.
    fn has_floats(&self) -> bool {
        !self.left_floats.is_empty() || !self.right_floats.is_empty()
    }

    /// Place a float and return its margin-box position.
    ///
    /// The float is placed at or below `cursor_y` and the top of every float placed before it
    /// (CSS 2 §9.5.1, rule 5), at the left or right one of `edges`, the content edges of its
    /// containing block, or beside the floats that reach past that edge (rules 1 and 2). From
    /// there it goes down only for a float that is in its way (rules 3, 7 and 8), so one that is
    /// wider than its containing block can pass the far edge.
    ///
    /// The positions given and returned are distances from the content start of the box that
    /// owns this context.
    pub fn place_float(
        &mut self,
        float_side: Float,
        margin_box_width: f32,
        margin_box_height: f32,
        cursor_y: f32,
        [left, right]: [f32; 2],
    ) -> Point {
        let earlier = self.left_floats.iter().chain(&self.right_floats);
        let mut y = earlier.map(|float| float.origin.y).fold(cursor_y, f32::max);
        let x = loop {
            let (lefts, rights) = self.ends_beside(y, margin_box_height);
            // Rule 3: the float may not pass a float of the other side.
            // Rule 7: beside a float of its own side it may not pass the far edge "unless it is
            // already as far to the left as possible", which it is when that float does not
            // reach the near edge.
            let (x, fits) = if float_side == Float::Right {
                let x = right.min(rights) - margin_box_width;
                let at_edge = rights >= right - FIT_SLACK;
                (
                    x.max(lefts),
                    x >= lefts - FIT_SLACK && (at_edge || x >= left - FIT_SLACK),
                )
            } else {
                let x = left.max(lefts);
                let end = x + margin_box_width;
                let at_edge = lefts <= left + FIT_SLACK;
                (
                    x,
                    end <= rights + FIT_SLACK && (at_edge || end <= right + FIT_SLACK),
                )
            };
            let next_y = self.next_clear_y(y, margin_box_height);
            if fits || next_y <= y {
                break x;
            }
            y = next_y;
        };

        let placed = Rect::new(x, y, margin_box_width, margin_box_height);

        match float_side {
            Float::Left => self.left_floats.push(placed),
            Float::Right => self.right_floats.push(placed),
            Float::None => {} // shouldn't happen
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

    /// Among the floats beside the span `[y, y+height)`, the furthest right edge of a left float
    /// and the furthest left edge of a right one; infinite where there is none.
    fn ends_beside(&self, y: f32, height: f32) -> (f32, f32) {
        let beside = |float: &&PlacedFloat| float.overlaps_span(y, height);
        (
            self.left_floats
                .iter()
                .filter(beside)
                .map(Rect::right)
                .fold(f32::NEG_INFINITY, f32::max),
            self.right_floats
                .iter()
                .filter(beside)
                .map(|float| float.origin.x)
                .fold(f32::INFINITY, f32::min),
        )
    }

    /// Find the next Y coordinate where a float clears (lowest bottom of
    /// the shallowest float that overlaps the vertical span `[y, y+height)`).
    ///
    /// Uses the same overlap condition as `ends_beside()` so that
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
/// measures from its own. The two starts are the distance between them, so neither depends on
/// where the formatting context is in the document.
#[derive(Clone, Copy, Debug)]
pub struct FloatFrame<'a> {
    ctx: &'a RefCell<FloatContext>,
    /// This box's start, as a block-axis distance from the content start of the box that
    /// owns `ctx`. One number on each axis is enough: a box with another block axis than its
    /// parent has its own context (`establishes_bfc`).
    start: f32,
    /// The same on the inline axis, from line-left.
    inline_start: f32,
}

/// Free inline interval in the caller's coordinates (CSS 2 §9.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Band {
    pub start: f32,
    pub end: f32,
    pub next: Option<f32>,
}

impl Band {
    pub fn width(self) -> f32 {
        (self.end - self.start).max(0.)
    }
}

impl<'a> FloatFrame<'a> {
    /// The frame of the box that owns `ctx`.
    pub(crate) fn new(ctx: &'a RefCell<FloatContext>) -> Self {
        Self {
            ctx,
            start: 0.0,
            inline_start: 0.0,
        }
    }

    /// The frame of a box that starts `inline` and `block` after this one on the two axes.
    pub(super) fn moved_by(self, inline: f32, block: f32) -> Self {
        Self {
            start: self.start + block,
            inline_start: self.inline_start + inline,
            ..self
        }
    }

    pub(crate) fn active(&self, width: f32) -> bool {
        let ctx = self.ctx.borrow();
        ctx.has_floats()
            && ctx.left_floats.iter().chain(&ctx.right_floats).any(|f| {
                f.size.height > 0.
                    && f.bottom() > self.start
                    && f.right() > self.inline_start
                    && f.origin.x < self.inline_start + width
            })
    }

    #[cfg(test)]
    pub(crate) fn count(self) -> usize {
        let (l, r) = self.counts();
        l + r
    }

    /// Keep line-left coordinates even for RTL. Only the line aligner
    /// interprets text direction. A zero-height line tests an interior point.
    pub(crate) fn band(self, reach: [f32; 2], y: f32, height: f32) -> Band {
        let ctx = self.ctx.borrow();
        // Compare in the same coordinates as next. Adding the origin back
        // can round a returned bottom down into the float again.
        let [left, right] = reach.map(|x| x + self.inline_start);
        let mut band = Band {
            start: reach[0],
            end: reach[1],
            next: None,
        };
        #[cfg(test)]
        let mut scanned = 0;
        for (floats, from_left) in [(&ctx.left_floats, true), (&ctx.right_floats, false)] {
            for f in floats {
                #[cfg(test)]
                {
                    scanned += 1;
                }
                let bottom = f.bottom() - self.start;
                if f.size.height <= 0.
                    || bottom <= y
                    || f.origin.y - self.start >= y + height
                    || f.right() <= left
                    || f.origin.x >= right
                {
                    continue;
                }
                if from_left {
                    band.start = band.start.max(f.right() - self.inline_start);
                } else {
                    band.end = band.end.min(f.origin.x - self.inline_start);
                }
                if bottom.is_finite() {
                    band.next = Some(band.next.map_or(bottom, |prev| prev.min(bottom)));
                }
            }
        }
        #[cfg(test)]
        assert!(scanned <= self.count());
        band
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
    /// (CSS 2 §9.5.1), in this box, whose content has the inline size `containing`. Returns the
    /// inline and block position of its margin box; both are, like `cursor`, distances from
    /// this box's start.
    pub(super) fn place(
        self,
        side: Float,
        inline: f32,
        block: f32,
        cursor: f32,
        containing: f32,
    ) -> Point {
        let edges = [self.inline_start, self.inline_start + containing];
        let placed =
            self.ctx
                .borrow_mut()
                .place_float(side, inline, block, self.start + cursor, edges);
        Point::new(placed.x - self.inline_start, placed.y - self.start)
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
    fn line_band_sees_only_the_reachable_overlap_in_local_coordinates() {
        let ctx = RefCell::new(FloatContext {
            left_floats: vec![
                Rect::new(0., 10., 40., 30.),
                Rect::new(0., 16., 70., 0.),
                Rect::new(0., 18., 80., -1.),
            ],
            right_floats: vec![Rect::new(90., 10., 20., 15.), Rect::new(115., 10., 15., 1.)],
        });
        let frame = FloatFrame::new(&ctx).moved_by(10., 5.);
        let free = Band {
            start: 0.,
            end: 100.,
            next: None,
        };
        assert_eq!(frame.band([0., 100.], 0., 5.), free);
        assert_eq!(frame.band([0., 100.], 5., 0.), free);
        let both = Band {
            start: 30.,
            end: 80.,
            next: Some(20.),
        };
        assert_eq!(frame.band([0., 100.], 6., 0.), both);
        assert_eq!(frame.band([0., 100.], 5., 14.), both);
        assert_eq!(
            frame.band([0., 100.], 20., 1.),
            Band {
                start: 30.,
                end: 100.,
                next: Some(35.)
            }
        );
        assert_eq!(frame.band([0., 100.], 35., 1.), free);
    }

    #[test]
    fn empty_context() {
        let ctx = FloatContext::default();
        assert!(!ctx.has_floats());
        assert_eq!(ctx.float_bottom(), 0.0);
    }

    #[test]
    fn place_left_float() {
        let mut ctx = FloatContext::default();
        let pos = ctx.place_float(Float::Left, 200.0, 100.0, 0.0, [0.0, 800.0]);
        assert_eq!(pos.x, 0.0);
        assert_eq!(pos.y, 0.0);
        assert!(ctx.has_floats());
        assert_eq!(ctx.float_bottom(), 100.0);
    }

    #[test]
    fn place_right_float() {
        let mut ctx = FloatContext::default();
        let pos = ctx.place_float(Float::Right, 200.0, 100.0, 0.0, [0.0, 800.0]);
        assert_eq!(pos.x, 600.0); // 800 - 200
        assert_eq!(pos.y, 0.0);
    }

    #[test]
    fn left_floats_stack_horizontally() {
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0, [0.0, 800.0]);
        let pos = ctx.place_float(Float::Left, 200.0, 100.0, 0.0, [0.0, 800.0]);
        assert_eq!(pos.x, 200.0); // next to the first float
        assert_eq!(pos.y, 0.0);
    }

    #[test]
    fn right_floats_stack_horizontally() {
        // CSS 2.1 §9.5.1 rule 3: right floats must not overlap.
        let mut ctx = FloatContext::default();
        let pos1 = ctx.place_float(Float::Right, 200.0, 100.0, 0.0, [0.0, 800.0]);
        assert_eq!(pos1.x, 600.0); // 800 - 200
        let pos2 = ctx.place_float(Float::Right, 200.0, 100.0, 0.0, [0.0, 800.0]);
        assert_eq!(pos2.x, 400.0); // 800 - 200 - 200
    }

    #[test]
    fn clear_left() {
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0, [0.0, 800.0]);
        let y = ctx.clear_y(Clear::Left, 0.0);
        assert_eq!(y, 100.0);
    }

    #[test]
    fn clear_right() {
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Right, 200.0, 150.0, 0.0, [0.0, 800.0]);
        let y = ctx.clear_y(Clear::Right, 0.0);
        assert_eq!(y, 150.0);
    }

    #[test]
    fn clear_both() {
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0, [0.0, 800.0]);
        ctx.place_float(Float::Right, 200.0, 150.0, 0.0, [0.0, 800.0]);
        let y = ctx.clear_y(Clear::Both, 0.0);
        assert_eq!(y, 150.0);
    }

    #[test]
    fn clear_none_unchanged() {
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 200.0, 100.0, 0.0, [0.0, 800.0]);
        let y = ctx.clear_y(Clear::None, 50.0);
        assert_eq!(y, 50.0);
    }

    #[test]
    fn float_drops_when_no_space() {
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 250.0, 100.0, 0.0, [0.0, 400.0]);
        // Second float doesn't fit beside the first (250 + 250 > 400).
        let pos = ctx.place_float(Float::Left, 250.0, 100.0, 0.0, [0.0, 400.0]);
        assert_eq!(pos.y, 100.0); // Drops below the first float
    }

    /// CSS 2 §9.5.1, rule 5.
    #[test]
    fn a_float_is_not_placed_above_an_earlier_one() {
        for (side, x) in [(Float::Left, 300.0), (Float::Right, 700.0)] {
            let mut ctx = FloatContext::default();
            ctx.place_float(Float::Left, 600.0, 100.0, 0.0, [0.0, 800.0]);
            let lower = ctx.place_float(Float::Left, 300.0, 50.0, 0.0, [0.0, 800.0]);
            assert_eq!(lower, Point::new(0.0, 100.0));
            let pos = ctx.place_float(side, 100.0, 10.0, 0.0, [0.0, 800.0]);
            assert_eq!(pos, Point::new(x, 100.0), "{side:?}");
        }
        // A top above the start of the context holds nothing down.
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 100.0, 50.0, -20.0, [0.0, 800.0]);
        let pos = ctx.place_float(Float::Left, 100.0, 50.0, 0.0, [0.0, 800.0]);
        assert_eq!(pos, Point::new(100.0, 0.0));
    }

    #[test]
    fn a_float_fits_in_a_room_up_to_the_slack_too_narrow() {
        for side in [Float::Left, Float::Right] {
            for (missing, y) in [(1.0 / 64.0, 0.0), (1.25 / 64.0, 100.0)] {
                let mut ctx = FloatContext::default();
                ctx.place_float(side, 700.0, 100.0, 0.0, [0.0, 800.0]);
                let pos = ctx.place_float(side, 100.0 + missing, 100.0, 0.0, [0.0, 800.0]);
                assert_eq!(pos.y, y, "{side:?}, {missing} missing");
            }
        }
    }

    #[test]
    fn float_drops_below_when_width_exhausted() {
        // Left float fills entire width. A second float must drop below it
        // instead of being stuck at y=0 (tests that the loop doesn't break
        // early on negative available width).
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 400.0, 80.0, 0.0, [0.0, 400.0]);
        // Second float can't fit at y=0 (available=0), drops below.
        let pos = ctx.place_float(Float::Left, 100.0, 50.0, 0.0, [0.0, 400.0]);
        assert_eq!(pos.y, 80.0);
    }

    #[test]
    fn oversized_right_float_allows_negative_x() {
        // A right float wider than the containing block should have its
        // right edge aligned with the containing block (negative x),
        // not clamped to left_used = 0.
        let mut ctx = FloatContext::default();
        let pos = ctx.place_float(Float::Right, 300.0, 50.0, 0.0, [0.0, 200.0]);
        assert_eq!(pos.x, -100.0); // 200 - 0 - 300 = -100
    }

    #[test]
    fn float_bottom_with_multiple() {
        let mut ctx = FloatContext::default();
        ctx.place_float(Float::Left, 200.0, 80.0, 0.0, [0.0, 800.0]);
        ctx.place_float(Float::Left, 200.0, 120.0, 0.0, [0.0, 800.0]);
        ctx.place_float(Float::Right, 200.0, 100.0, 50.0, [0.0, 800.0]);
        assert_eq!(ctx.float_bottom(), 150.0); // max(80, 120, 50+100)
    }
}
