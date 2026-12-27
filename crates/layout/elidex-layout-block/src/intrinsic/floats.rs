//! The floats beside the content of a block measure.

use elidex_plugin::{Clear, ComputedStyle};

/// The floats that the boxes of one block formatting context share in a measure. A pair is the
/// line-left and the line-right side.
#[derive(Clone, Copy, Default)]
pub(super) struct Floats {
    /// How far the floats since the last `clear` of the side reach, from the content edge of
    /// the box the measure started at.
    pub(super) held: [Option<f32>; 2],
    /// The content edges of the box that is walked, from the same edges.
    edges: [f32; 2],
    /// The sides whose floats hang on the end edge of a box with a definite inline size.
    pub(super) skipped: [bool; 2],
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

    /// Put a float of the outer size `outer` beside the others of `side`.
    pub(super) fn place(&mut self, side: usize, outer: f32) {
        self.held[side] = Some(self.edges[side] + self.beside(side) + outer.max(0.0));
    }

    /// The same floats in a child that shares them; `held` comes back from it.
    pub(super) fn inside(mut self, style: &ComputedStyle, horizontal: bool) -> Self {
        for edge in [
            crate::resolve_margins(style, 0.0),
            crate::sanitize_border(style),
            crate::sanitize_padding(style),
        ] {
            self.edges[0] += if horizontal { edge.left } else { edge.top };
            self.edges[1] += if horizontal { edge.right } else { edge.bottom };
        }
        self
    }

    /// Whether the size of a child is not read: in a box with a definite inline size, all but
    /// those of the floats (`side`) that count outside it.
    pub(super) fn skips(&self, side: Option<usize>) -> bool {
        side.map_or(self.skipped != [false; 2], |side| self.skipped[side])
    }
}
