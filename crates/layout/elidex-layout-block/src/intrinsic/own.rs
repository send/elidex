//! A box's own sizing on one axis and the box rule over it (CSS Sizing 3 §5.2, §5.2.1).

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{BoxSizing, ComputedStyle, Dimension};

use crate::IntrinsicSizes;
use crate::{get_style, resolve_margins, sanitize, sanitize_border, sanitize_padding};

/// A preferred or maximum size as the contribution reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stated {
    /// `auto` (for a maximum: `none`).
    Auto,
    /// A finite length, as a content-box length.
    Length(f32),
    /// A percentage of the size being measured: cyclic (CSS Sizing 3 §5.2.1).
    Cyclic,
}

/// A box's own sizing on one physical axis, as a contribution reads it. Every length is a
/// content-box length: `box-sizing` is applied here, for every box, and nowhere else in the
/// measure (CSS Sizing 3 §3.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnSizing {
    pub preferred: Stated,
    /// The minimum size; a percentage is zero (CSS Sizing 3 §5.2.1 rule 4).
    pub min: f32,
    /// The maximum size; `Auto` is no maximum.
    pub max: Stated,
    /// Whether `replaced_size` answers for the box: its content sizes are the replaced-size
    /// solver's answer on the asked axis (`content_sizes`).
    pub replaced: bool,
    /// Whether rule 3 of CSS Sizing 3 §5.2.1 applies (`is_compressible_replaced`). Not implied
    /// by `replaced`.
    pub compressible: bool,
    /// The other axis's minimum size, if it is a length, taken through the natural ratio. Only
    /// rule 3 reads it (§5.2.1 resolves a percentage minimum of the other axis against zero).
    pub transferred_min: Option<f32>,
    /// Padding plus border on the axis, percentages as zero (§5.2.1 rule 4).
    pub edges: f32,
    /// Margins on the axis; `auto` and percentages as zero (§5.2.1 rule 4).
    pub margins: f32,
}

impl OwnSizing {
    /// The box rule: content sizes in, outer contribution out (CSS Sizing 3 §5.2, §5.2.1).
    /// `content` runs only when the result depends on it (not when the preferred size is a
    /// length).
    pub fn contribution(&self, content: impl FnOnce() -> IntrinsicSizes) -> IntrinsicSizes {
        let border_box = self.border_box(content);
        IntrinsicSizes {
            min_content: border_box.min_content + self.margins,
            max_content: border_box.max_content + self.margins,
        }
    }

    /// The box rule without the margins: the border-box form of the contribution.
    ///
    /// Preferred size if it is a length, otherwise the content sizes (a cyclic percentage
    /// behaves as `auto`, rule 1, except that a compressible box's min-content is zero, rule
    /// 3); then the maximum (a cyclic maximum caps a compressible box's min-content at zero
    /// and does nothing else); then, where a cyclic size made the min-content zero, the other
    /// axis's minimum through the ratio (rule 3); then the minimum, which wins over the
    /// maximum (CSS 2 §10.4). The two sizes go through these steps apart, the max-content is
    /// floored by the min-content, and padding and border are added.
    pub fn border_box(&self, content: impl FnOnce() -> IntrinsicSizes) -> IntrinsicSizes {
        let (mut min, mut max, mut compressed) = match self.preferred {
            Stated::Length(size) => (size, size, false),
            Stated::Auto => {
                let c = content();
                (c.min_content, c.max_content, false)
            }
            Stated::Cyclic => {
                let c = content();
                if self.compressible {
                    (0.0, c.max_content, true)
                } else {
                    (c.min_content, c.max_content, false)
                }
            }
        };
        match self.max {
            Stated::Length(limit) => {
                min = min.min(limit);
                max = max.min(limit);
            }
            Stated::Cyclic if self.compressible => {
                min = 0.0;
                compressed = true;
            }
            Stated::Cyclic | Stated::Auto => {}
        }
        if compressed {
            if let Some(transferred) = self.transferred_min {
                min = min.max(transferred);
            }
        }
        min = min.max(self.min);
        max = max.max(self.min).max(min);
        IntrinsicSizes {
            min_content: min + self.edges,
            max_content: max + self.edges,
        }
    }
}

/// A box's own sizing on the horizontal or vertical axis (CSS Sizing 3 §5.2). Reads the style
/// and the natural size; walks nothing.
#[must_use]
pub fn own_sizing(dom: &EcsDom, entity: Entity, horizontal: bool) -> OwnSizing {
    let style = get_style(dom, entity);
    own_sizing_of(dom, entity, &style, horizontal)
}

pub(super) fn own_sizing_of(
    dom: &EcsDom,
    entity: Entity,
    style: &ComputedStyle,
    horizontal: bool,
) -> OwnSizing {
    let padding = sanitize_padding(style);
    let border = sanitize_border(style);
    let margin = resolve_margins(style, 0.0);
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
    let (preferred, min, max, other_min) = if horizontal {
        (
            style.width,
            style.min_width,
            style.max_width,
            style.min_height,
        )
    } else {
        (
            style.height,
            style.min_height,
            style.max_height,
            style.min_width,
        )
    };
    let border_box = style.box_sizing == BoxSizing::BorderBox;
    let content_box = |size: f32, pb: f32| {
        if border_box {
            (size - pb).max(0.0)
        } else {
            sanitize(size).max(0.0)
        }
    };
    let stated = |dim: Dimension| match dim {
        Dimension::Length(px) if px.is_finite() => Stated::Length(content_box(px, edges)),
        Dimension::Percentage(_) => Stated::Cyclic,
        _ => Stated::Auto,
    };
    let min = match min {
        Dimension::Length(px) if px.is_finite() => content_box(px, edges),
        _ => 0.0,
    };
    let natural = crate::helpers::replaced_size(dom, entity, None);
    let transferred_min = natural.and_then(|natural| natural.ratio).and_then(|ratio| {
        let Dimension::Length(px) = other_min else {
            return None;
        };
        px.is_finite().then(|| {
            let other = content_box(px, other_edges);
            if horizontal {
                other * ratio
            } else {
                other / ratio
            }
        })
    });
    OwnSizing {
        preferred: stated(preferred),
        min,
        max: stated(max),
        replaced: natural.is_some(),
        compressible: crate::helpers::is_compressible_replaced(dom, entity),
        transferred_min,
        edges,
        margins,
    }
}
