//! Which `white-space` decides whether a line can start at an inline item (CSS Text 3 §5.5).

use elidex_plugin::WhiteSpace;

use super::whitespace::allows_soft_wraps;
use super::{is_collapsible_space, InlineItem, StyledRun};

/// The number of boxes around a box, up to the block container, and its `white-space`.
#[derive(Clone, Copy)]
pub(crate) struct Level(pub(super) u32, pub(super) WhiteSpace);

impl Level {
    /// Deeper than every box.
    pub(super) const NONE: Self = Self(u32::MAX, WhiteSpace::Normal);

    pub(super) fn shallower(self, other: Self) -> Self {
        if other.0 < self.0 {
            other
        } else {
            self
        }
    }
}

/// Moves `since`, the nearest common ancestor of the last of `items` and the one before it, to
/// that item. What comes next starts from `around`, the box that the item is in.
pub(super) fn store_ancestor(items: &mut [InlineItem], since: &mut Level, around: Level) {
    if let Some(InlineItem::Text(StyledRun { before, .. }) | InlineItem::Atomic { before, .. }) =
        items.last_mut()
    {
        *before = std::mem::replace(since, around);
    }
}

/// Puts in `before` of each item with content the `white-space` that decides whether a line can
/// start there. It holds the common ancestor of the item and the one before it until then.
///
/// At white space in text its own box decides. The spaces of `pre` do not disappear at the end
/// of a line, so at them, as between two other characters and after an atomic, the nearest
/// common ancestor does. A line can start at an atomic after such white space if either allows
/// it: the opportunity before an atomic is there beside the one of the space.
pub(super) fn settle_line_starts(items: &mut [InlineItem]) {
    let mut ancestor = Level::NONE;
    // Whether the last content is text, and the `white-space` of the space at its end.
    let (mut after_text, mut space) = (false, None);
    for item in items {
        let (before, own, text) = match item {
            InlineItem::Text(run) => (&mut run.before, Some(run.white_space), run.text.as_str()),
            InlineItem::Atomic { before, .. } => (before, None, ""),
            InlineItem::Placeholder(_) => continue,
        };
        ancestor = ancestor.shallower(*before);
        if own.is_some() && text.is_empty() {
            continue;
        }
        let disappears = own.filter(|own| *own != WhiteSpace::Pre);
        let leading = disappears.filter(|_| after_text && text.starts_with(is_collapsible_space));
        let at_atomic = own.is_none() && allows_soft_wraps(ancestor.1);
        let of_space = leading.or(space).filter(|_| !at_atomic);
        before.1 = of_space.unwrap_or(ancestor.1);
        ancestor = Level::NONE;
        after_text = own.is_some();
        space = disappears.filter(|_| text.ends_with(is_collapsible_space));
    }
}
