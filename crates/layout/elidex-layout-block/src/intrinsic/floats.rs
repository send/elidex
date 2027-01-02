//! The floats beside the content of a block measure.

use elidex_plugin::{Clear, ComputedStyle, Dimension, WritingModeContext};

use super::own::{OwnSizing, Stated};

/// What is known of the content inline size of a box in a measure.
#[derive(Clone, Copy, Default)]
pub(super) struct Room {
    /// The size, where it does not depend on the contents. Percentages in the box resolve
    /// against it: they are not cyclic (CSS Sizing 3 §5.2.1).
    pub(super) size: Option<f32>,
    /// The most that it can be: `size`, or what a maximum size leaves.
    pub(super) limit: Option<f32>,
}

/// The floats that the boxes of one block formatting context share in a measure. A pair is the
/// line-left and the line-right side.
#[derive(Clone, Copy, Default)]
pub(super) struct Floats {
    /// How far the floats since the last `clear` of the side reach, from the content edge of
    /// the box the measure started at.
    held: [Option<f32>; 2],
    /// The most that the floats of both sides took together. A `clear` does not lower it.
    pub(super) widest: f32,
    /// The content edges of the box that is walked, from the same edges as `held`.
    edges: [f32; 2],
    /// The sides whose floats hang on the end edge of a box with a definite inline size.
    skipped: [bool; 2],
    /// The box that is walked.
    pub(super) room: Room,
}

impl Floats {
    /// L or R: what the floats of `side` take from the content edge of the walked box.
    fn beside(&self, side: usize) -> f32 {
        self.held[side].map_or(0.0, |held| (held - self.edges[side]).max(0.0))
    }

    /// L + R.
    pub(super) fn width(&self) -> f32 {
        self.beside(0) + self.beside(1)
    }

    /// `clear` puts what follows below the floats of its sides (CSS 2 §9.5.2).
    pub(super) fn clear(&mut self, clear: Clear) {
        for (held, side) in self.held.iter_mut().zip([Clear::Left, Clear::Right]) {
            if clear == side || clear == Clear::Both {
                *held = None;
            }
        }
    }

    /// Put a float of the outer size `outer` beside the others of `side`. Where the walked box
    /// has no room for it, it goes below them (CSS 2 §9.5.1, rule 7).
    pub(super) fn place(&mut self, side: usize, outer: f32) {
        let beside = self.beside(side);
        let mut reach = beside + outer.max(0.0);
        if let Some(limit) = self.room.limit {
            reach = reach.min(limit.max(outer)).max(beside);
        }
        self.held[side] = Some(self.edges[side] + reach);
        let both = self.held.map(|held| held.unwrap_or(0.0).max(0.0));
        self.widest = self.widest.max(both[0] + both[1]);
    }

    /// `place` for a float of no height: the floats before it are beside it (CSS 2 §9.5.1, rules 2
    /// and 3), and it takes nothing from what follows.
    pub(super) fn place_flat(&mut self, side: usize, outer: f32) {
        let before = self.held;
        self.place(side, outer);
        self.held = before;
    }

    /// The same floats in a child that shares them, `own` its sizing on the inline axis of
    /// `flow`.
    ///
    /// In unlimited space a box with a definite inline size is at the start edge of its
    /// container, or at the end edge if only its start margin is `auto` (CSS 2 §10.3.3). The
    /// floats in it at that edge count outside it; those at its other edge hang on the box and
    /// do not. With both margins `auto` it is in the middle, where neither edge is that of the
    /// container: both sides count, which can still be too little for a float beside the box.
    pub(super) fn inside(
        mut self,
        style: &ComputedStyle,
        own: &OwnSizing,
        flow: WritingModeContext,
    ) -> Self {
        let basis = self.room.size.unwrap_or(0.0);
        let horizontal = flow.is_horizontal();
        for edge in [
            crate::resolve_margins(style, basis),
            crate::sanitize_border(style),
            crate::resolve_padding(style, basis),
        ] {
            self.edges[0] += if horizontal { edge.left } else { edge.top };
            self.edges[1] += if horizontal { edge.right } else { edge.bottom };
        }
        if matches!(own.preferred, Stated::Length(_)) {
            let margins = if horizontal {
                [&style.margin_left, &style.margin_right]
            } else {
                [&style.margin_top, &style.margin_bottom]
            };
            let auto = margins.map(|margin| matches!(margin, Dimension::Auto));
            let start = usize::from(flow.is_inline_reversed());
            match (auto[start], auto[1 - start]) {
                (true, true) => {}
                (true, false) => self.skipped[start] = true,
                (false, _) => self.skipped[1 - start] = true,
            }
        }
        self.room = Room {
            size: own.content_size_in(self.room.size),
            limit: own.content_limit_in(self.room.limit),
        };
        self
    }

    /// The floats as a child that shares them, `inside`, leaves them.
    pub(super) fn leave(&mut self, inside: &Self) {
        self.held = inside.held;
        self.widest = inside.widest;
    }

    /// Whether the size of a child is not read: in a box with a known inline size, all but
    /// those of the floats (`side`) that count outside it.
    pub(super) fn skips(&self, side: Option<usize>) -> bool {
        side.map_or(self.room.size.is_some(), |side| self.skipped[side])
    }
}
