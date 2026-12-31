//! A box's own sizing on one axis and the box rule over it (CSS Sizing 3 §5.2, §5.2.1).

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{BoxSizing, ComputedStyle, Dimension, Display, Size};

use super::ContentSizes;
use crate::block::AxisSizing;
use crate::{get_style, resolve_margins, resolve_padding, sanitize, sanitize_border};

/// A preferred or maximum size as the contribution reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stated {
    /// `auto` (for a maximum: `none`).
    Auto,
    /// A finite length, as a content-box length.
    Length(f32),
    /// Content-box length with the cyclic percentage set to zero (CSS Sizing 3 §5.2.1).
    Cyclic(f32),
}

/// A box's own sizing on one physical axis, as a contribution reads it. Every length is a
/// content-box length: `box-sizing` is applied here, for every box, and nowhere else in the
/// measure (CSS Sizing 3 §3.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnSizing {
    pub preferred: Stated,
    /// The minimum size; a cyclic percentage is zero (CSS Sizing 3 §5.2.1 rule 4).
    pub min: f32,
    /// The maximum size; `Auto` is no maximum.
    pub max: Stated,
    /// Whether `sizing_natural_size` answers for the box: its content sizes are the replaced-size
    /// solver's answer on the asked axis (`content_sizes`).
    pub replaced: bool,
    /// Whether rule 3 of CSS Sizing 3 §5.2.1 applies (`is_compressible_replaced`). Not implied
    /// by `replaced`.
    pub compressible: bool,
    /// Whether the box is a table, which is never narrower than its content (`border_box`).
    pub table: bool,
    /// The other axis's minimum size, if it is a length, taken through the natural ratio. Only
    /// rule 3 reads it (§5.2.1 resolves a percentage minimum of the other axis against zero).
    pub transferred_min: Option<f32>,
    /// Padding plus border on the axis, cyclic percentages as zero (§5.2.1 rule 4).
    pub edges: f32,
    /// Margins on the axis; `auto` and cyclic percentages as zero (§5.2.1 rule 4).
    pub margins: f32,
}

impl OwnSizing {
    /// The box rule: content sizes in, outer contribution out (CSS Sizing 3 §5.2, §5.2.1).
    /// `content` runs only when the result depends on it (not when the preferred size is a
    /// length, except for a table).
    pub fn contribution(&self, content: impl FnOnce() -> ContentSizes) -> ContentSizes {
        self.border_box(content).plus(self.margins)
    }

    /// The box rule without the margins: the border-box form of the contribution.
    ///
    /// Preferred size if it is a length, otherwise the content sizes (a cyclic percentage
    /// behaves as `auto`, rule 1). For a compressible box's min-content, resolve the
    /// cyclic part of the preferred and maximum sizes against zero, then apply the other
    /// axis's minimum through the ratio (rule 3); then the minimum, which wins over the
    /// maximum (CSS 2 §10.4). The two sizes go through these steps apart, the max-content is
    /// floored by the min-content, and padding and border are added. Without a min-content, which
    /// is never larger than the max-content (`Wanted`), the floor is what the box
    /// itself gives; a table reads it, so its asker asks for both.
    pub fn border_box(&self, content: impl FnOnce() -> ContentSizes) -> ContentSizes {
        if !self.table {
            return self.limited(content);
        }
        // CSS Tables 3 §3.9.1: "The used min-width of a table is the greater of the resolved
        // min-width, CAPMIN, and GRIDMIN."
        let content = content();
        let mut own = *self;
        own.min = own.min.max(content.both().min_content);
        own.limited(|| content)
    }

    /// [`Self::border_box`] of a box that is no table.
    fn limited(&self, content: impl FnOnce() -> ContentSizes) -> ContentSizes {
        let (mut min, mut max, mut compressed) = match self.preferred {
            Stated::Length(size) => (Some(size), size, false),
            Stated::Auto => {
                let c = content();
                (c.min, c.max, false)
            }
            Stated::Cyclic(fixed) => {
                let c = content();
                if self.compressible {
                    (Some(fixed), c.max, true)
                } else {
                    (c.min, c.max, false)
                }
            }
        };
        match self.max {
            Stated::Length(limit) => {
                min = min.map(|min| min.min(limit));
                max = max.min(limit);
            }
            Stated::Cyclic(limit) if self.compressible => {
                min = min.map(|min| min.min(limit));
                compressed = true;
            }
            Stated::Cyclic(_) | Stated::Auto => {}
        }
        let transferred = self.transferred_min.filter(|_| compressed);
        let floor = transferred.map_or(self.min, |transferred| transferred.max(self.min));
        min = min.map(|min| min.max(floor));
        max = max.max(min.unwrap_or(floor));
        ContentSizes { min, max }.plus(self.edges)
    }
}

impl OwnSizing {
    /// The content size where it does not depend on the contents: a length, or what the box
    /// leaves of `available`, the size of its containing block.
    pub(super) fn content_size_in(&self, available: Option<f32>) -> Option<f32> {
        let size = match self.preferred {
            Stated::Length(size) => size,
            Stated::Auto | Stated::Cyclic(_) => available? - self.margins - self.edges,
        };
        Some(
            self.maximum()
                .map_or(size, |max| size.min(max))
                .max(self.min),
        )
    }

    /// The most that the content size can be, in a containing block of at most `available`.
    pub(super) fn content_limit_in(&self, available: Option<f32>) -> Option<f32> {
        self.content_size_in(available)
            .or_else(|| self.maximum().map(|max| max.max(self.min)))
    }

    /// The maximum size, if it is a length.
    #[must_use]
    pub fn maximum(&self) -> Option<f32> {
        match self.max {
            Stated::Length(max) => Some(max),
            Stated::Auto | Stated::Cyclic(_) => None,
        }
    }
}

/// A box's own sizing on the horizontal or vertical axis (CSS Sizing 3 §5.2). Reads the style
/// and the natural size; walks nothing.
#[must_use]
pub fn own_sizing(dom: &EcsDom, entity: Entity, horizontal: bool) -> OwnSizing {
    let style = get_style(dom, entity);
    own_sizing_of(dom, entity, &style, horizontal, None)
}

/// `reference`: what percentages on the axis resolve against, or `None` where they are cyclic.
pub(super) fn own_sizing_of(
    dom: &EcsDom,
    entity: Entity,
    style: &ComputedStyle,
    horizontal: bool,
    reference: Option<f32>,
) -> OwnSizing {
    sizing_and_ratio(
        dom,
        entity,
        style,
        horizontal,
        reference,
        Size {
            width: false,
            height: false,
        },
    )
    .0
}

pub(super) fn sizing_and_ratio(
    dom: &EcsDom,
    entity: Entity,
    style: &ComputedStyle,
    horizontal: bool,
    reference: Option<f32>,
    subgridded: Size<bool>,
) -> (OwnSizing, Option<f32>) {
    let basis = reference.unwrap_or(0.0);
    let padding = resolve_padding(style, basis);
    let border = sanitize_border(style);
    let margin = resolve_margins(style, basis);
    let (edges, margins, other_edges) = if horizontal {
        (
            padding.horizontal() + border.horizontal(),
            margin.horizontal(),
            padding.vertical() + border.vertical(),
        )
    } else {
        (
            padding.vertical() + border.vertical(),
            margin.vertical(),
            padding.horizontal() + border.horizontal(),
        )
    };
    let [preferred, min, max] = AxisSizing::dimensions(style, subgridded, horizontal);
    let [_, other_min, _] = AxisSizing::dimensions(style, subgridded, !horizontal);
    let border_box = style.box_sizing == BoxSizing::BorderBox;
    let content_box = |size: f32, pb: f32| {
        if border_box {
            (size - pb).max(0.0)
        } else {
            sanitize(size).max(0.0)
        }
    };
    let stated = |dim: &Dimension| {
        if reference.is_none() && dim.depends_on_percentage() {
            Stated::Cyclic(content_box(
                dim.used_value(Some(0.)).unwrap_or_default(),
                edges,
            ))
        } else {
            dim.used_value(reference)
                .map_or(Stated::Auto, |px| Stated::Length(content_box(px, edges)))
        }
    };
    let min = content_box(min.used_value(Some(basis)).unwrap_or_default(), edges);
    let natural = crate::helpers::sizing_natural_size(dom, entity, style, None);
    let transferred_min = natural.and_then(|natural| natural.ratio).and_then(|ratio| {
        other_min.used_value(Some(0.)).map(|px| {
            let other = content_box(px, other_edges);
            if horizontal {
                other * ratio
            } else {
                other / ratio
            }
        })
    });
    (
        OwnSizing {
            preferred: stated(preferred),
            min,
            max: stated(max),
            replaced: natural.is_some(),
            compressible: crate::helpers::is_compressible_replaced(dom, entity),
            table: natural.is_none()
                && matches!(style.display, Display::Table | Display::InlineTable),
            transferred_min,
            edges,
            margins,
        },
        natural.and_then(|n| n.ratio),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box rule gives the same max-content without a min-content (`Wanted`).
    #[test]
    fn the_max_content_does_not_need_the_min_content() {
        let stated = [Stated::Auto, Stated::Length(30.0), Stated::Cyclic(30.0)];
        for preferred in stated {
            for max in stated {
                for min in [0.0, 70.0] {
                    for (compressible, transferred_min) in
                        [(false, None), (true, None), (true, Some(90.0))]
                    {
                        let own = OwnSizing {
                            preferred,
                            min,
                            max,
                            replaced: false,
                            compressible,
                            table: false,
                            transferred_min,
                            edges: 3.0,
                            margins: -5.0,
                        };
                        for (min, max) in [(0.0, 20.0), (50.0, 50.0), (20.0, 100.0)] {
                            let sizes = |min| ContentSizes { min, max };
                            let both = own.contribution(|| sizes(Some(min))).max;
                            let alone = own.contribution(|| sizes(None)).max;
                            assert!((both - alone).abs() < 0.001, "{own:?} {min} {max}");
                        }
                    }
                }
            }
        }
    }
}
