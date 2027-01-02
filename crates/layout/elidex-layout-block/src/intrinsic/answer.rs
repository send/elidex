//! The answer to a question for content sizes.

use crate::IntrinsicSizes;

/// The content sizes or the contribution of a box, as its measure answers. A min-content size
/// that was not asked for is absent, never zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentSizes {
    pub(crate) min: Option<f32>,
    pub(crate) max: f32,
}

impl ContentSizes {
    /// The sizes of nothing.
    pub(crate) const ZERO: Self = Self {
        min: Some(0.0),
        max: 0.0,
    };

    /// Both sizes, for an asker that asked for both.
    #[must_use]
    pub fn both(self) -> IntrinsicSizes {
        debug_assert!(self.min.is_some(), "the min-content size was not asked for");
        IntrinsicSizes {
            min_content: self.min.unwrap_or(self.max),
            max_content: self.max,
        }
    }

    /// The larger of two answers, each size apart.
    pub(super) fn largest(self, other: Self) -> Self {
        Self {
            min: self.min.zip(other.min).map(|(a, b)| a.max(b)),
            max: self.max.max(other.max),
        }
    }

    /// With `edges` around, which can be negative.
    pub(super) fn plus(self, edges: f32) -> Self {
        Self {
            min: self.min.map(|min| min + edges),
            max: self.max + edges,
        }
    }
}

impl From<IntrinsicSizes> for ContentSizes {
    fn from(sizes: IntrinsicSizes) -> Self {
        Self {
            min: Some(sizes.min_content),
            max: sizes.max_content,
        }
    }
}
