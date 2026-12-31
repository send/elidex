//! Display list types for the rendering pipeline.
//!
//! A [`DisplayList`] is a flat list of [`DisplayItem`]s in painter's order
//! (back-to-front). The layout engine produces `LayoutBox` components; the
//! display list builder converts those into paint commands that can be
//! submitted to a GPU renderer.

use std::sync::Arc;

use elidex_ecs::Blob;
use elidex_plugin::{CssColor, NavigableId, Point, Rect, Size, Vector};
use elidex_text::FontData;

/// A positioned glyph in the display list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphEntry {
    /// Glyph ID in the font.
    pub glyph_id: u32,
    /// Position in pixels.
    pub position: Point,
}

/// Geometry shared by decoded and generated images. All lengths are CSS pixels.
#[derive(Clone, Debug)]
pub struct TilePattern {
    /// One full tile in document coordinates, before clipping.
    pub tile: Rect,
    /// Distance between tile origins. Zero means no repetition on that axis.
    pub step: Size,
    /// Corner radii of the painting area.
    pub radii: [f32; 4],
    /// A display-list clone shares the last raster at its device resolution.
    pub(crate) raster: Option<Arc<std::sync::Mutex<Option<vello::peniko::ImageData>>>>,
}

impl TilePattern {
    #[must_use]
    pub fn new(tile: Rect, step: Size, radii: [f32; 4]) -> Self {
        let raster = (step != Size::ZERO).then(Default::default);
        Self {
            tile,
            step,
            radii,
            raster,
        }
    }
}

/// A single paint operation in the display list.
#[derive(Clone, Debug)]
pub enum DisplayItem {
    /// CSS Color 4 §3.3. Start an isolated group, including descendants.
    PushOpacity {
        /// Alpha applied once when the completed group is composited.
        alpha: f32,
    },
    /// Composite the current group into the enclosing one.
    PopOpacity,
    /// Fill a rectangle with a solid color.
    SolidRect {
        /// The rectangle to fill.
        rect: Rect,
        /// The fill color.
        color: CssColor,
    },
    /// Fill a rounded rectangle with a solid color.
    RoundedRect {
        /// The rectangle to fill.
        rect: Rect,
        /// Per-corner radii `[top-left, top-right, bottom-right, bottom-left]` in pixels.
        radii: [f32; 4],
        /// The fill color.
        color: CssColor,
    },
    /// Stroke (outline) a rounded rectangle.
    StrokedRoundedRect {
        /// The rectangle to stroke.
        rect: Rect,
        /// Per-corner radii `[top-left, top-right, bottom-right, bottom-left]` in pixels.
        radii: [f32; 4],
        /// Stroke line width in pixels.
        stroke_width: f32,
        /// The stroke color.
        color: CssColor,
    },
    /// Draw a decoded image.
    Image {
        /// The painting area (clip boundary).
        painting_area: Rect,
        /// Placement and repetition of the unclipped image.
        pattern: TilePattern,
        /// Decoded RGBA8 pixel data.
        pixels: Blob<u8>,
        /// Image width in pixels.
        image_width: u32,
        /// Image height in pixels.
        image_height: u32,
    },
    /// Draw a linear gradient.
    LinearGradient {
        /// The painting area.
        painting_area: Rect,
        /// Placement and repetition of the unclipped image.
        pattern: TilePattern,
        /// Gradient line angle in degrees (0 = to top, 90 = to right).
        angle: f32,
        /// Resolved color stops with normalized positions (0.0–1.0).
        stops: Vec<(f32, CssColor)>,
        /// Whether this is a repeating gradient.
        repeating: bool,
    },
    /// Draw a radial gradient.
    RadialGradient {
        /// The painting area.
        painting_area: Rect,
        /// Placement and repetition of the unclipped image.
        pattern: TilePattern,
        /// Center in document coordinates on the reference tile.
        center: Point,
        /// Ellipse radii in pixels.
        radii: Size,
        /// Resolved color stops with normalized positions (0.0–1.0).
        stops: Vec<(f32, CssColor)>,
        /// Whether this is a repeating gradient.
        repeating: bool,
    },
    /// Draw a conic gradient.
    ConicGradient {
        /// The painting area.
        painting_area: Rect,
        /// Placement and repetition of the unclipped image.
        pattern: TilePattern,
        /// Center in document coordinates on the reference tile.
        center: Point,
        /// Start angle in degrees.
        start_angle: f32,
        /// End angle in degrees.
        end_angle: f32,
        /// Resolved angular color stops with positions in degrees.
        stops: Vec<(f32, CssColor)>,
        /// Whether this is a repeating gradient.
        repeating: bool,
    },
    /// Draw a border ring between an outer and inner rounded rectangle.
    /// Used when border-radius is set with uniform border color.
    RoundedBorderRing {
        /// Outer rectangle (border-box).
        outer_rect: Rect,
        /// Outer corner radii `[top-left, top-right, bottom-right, bottom-left]`.
        outer_radii: [f32; 4],
        /// Inner rectangle (padding-box).
        inner_rect: Rect,
        /// Inner corner radii `[top-left, top-right, bottom-right, bottom-left]`.
        inner_radii: [f32; 4],
        /// Border color (uniform for all sides).
        color: CssColor,
    },
    /// Draw a border segment with a specific line style (dashed, dotted).
    ///
    /// The segment is rendered as a stroked line along the center of the
    /// border edge. Dash patterns and cap styles control the appearance.
    StyledBorderSegment {
        /// Start point of the border line center.
        start: Point,
        /// End point of the border line center.
        end: Point,
        /// Border width (stroke width).
        width: f32,
        /// Dash pattern: `[dash_length, gap_length]`. Empty = solid.
        dashes: Vec<f32>,
        /// Whether to use round caps (for dotted: dots are circles).
        round_caps: bool,
        /// The border color.
        color: CssColor,
    },
    /// Begin a clip region (for `overflow: hidden` or background-clip).
    PushClip {
        /// The clipping rectangle.
        rect: Rect,
        /// Per-corner radii `[top-left, top-right, bottom-right, bottom-left]`.
        /// `[0.0; 4]` = rectangular clip.
        radii: [f32; 4],
    },
    /// End a clip region.
    PopClip,
    /// Begin a 2D affine transform region (CSS Transforms L1/L2, 3D projected to 2D).
    /// Coefficients `[a, b, c, d, e, f]` = `| a c e | / | b d f | / | 0 0 1 |`
    PushTransform {
        /// The projected 2D affine transform.
        affine: [f64; 6],
    },
    /// End a transform region.
    PopTransform,
    /// Begin scroll translation.
    ///
    /// Translates all subsequent items by `(-offset.0, -offset.1)` until
    /// the matching `PopScrollOffset`. Fixed-position elements emit a
    /// `PopScrollOffset`/`PushScrollOffset` pair around themselves to
    /// cancel the scroll translation.
    PushScrollOffset {
        /// The container entity, or None for the viewport.
        owner: Option<elidex_ecs::Entity>,
        /// Scroll offset `(x, y)` in pixels (displacement).
        scroll_offset: Vector,
    },
    /// End scroll translation.
    PopScrollOffset,
    /// The box of an `<iframe>`, which shows its content navigable.
    ///
    /// The navigable's list is in the [`Picture`](crate::Picture). It is translated by
    /// `offset` and clipped to `clip`. With no list there, nothing is drawn.
    Frame {
        /// The content navigable (HTML §7.3.1.3).
        navigable: NavigableId,
        /// Position of the content box in the coordinates of this list.
        offset: Point,
        /// The content box.
        clip: Rect,
    },
    /// Draw shaped text glyphs.
    Text {
        /// Positioned glyphs.
        glyphs: Vec<GlyphEntry>,
        /// Font file and face index, shared with the font database.
        font: FontData,
        /// Font size in pixels.
        font_size: f32,
        /// Text color.
        color: CssColor,
    },
}

/// A flat list of [`DisplayItem`]s in painter's order.
#[derive(Clone, Debug, Default)]
pub struct DisplayList(pub(crate) Vec<DisplayItem>);

impl DisplayList {
    /// Append a display item.
    pub(crate) fn push(&mut self, item: DisplayItem) {
        self.0.push(item);
    }

    /// Iterate over display items in painter's order.
    pub fn iter(&self) -> impl Iterator<Item = &DisplayItem> {
        self.0.iter()
    }

    /// Inspect commands in painter's order with the opacity groups that enclose
    /// each command, outermost first. For fixture assertions only. The individual
    /// alphas are not multipliers on the paint colors (CSS Color 4 §3.3).
    #[cfg(any(test, feature = "fixtures"))]
    pub fn grouped_items(&self) -> impl Iterator<Item = (&DisplayItem, Vec<f32>)> {
        let mut groups = Vec::new();
        let mut out = Vec::new();
        for item in &self.0 {
            match item {
                DisplayItem::PushOpacity { alpha } => groups.push(*alpha),
                DisplayItem::PopOpacity => {
                    groups.pop().expect("unmatched opacity end");
                }
                DisplayItem::SolidRect { .. }
                | DisplayItem::RoundedRect { .. }
                | DisplayItem::StrokedRoundedRect { .. }
                | DisplayItem::RoundedBorderRing { .. }
                | DisplayItem::StyledBorderSegment { .. }
                | DisplayItem::Image { .. }
                | DisplayItem::LinearGradient { .. }
                | DisplayItem::RadialGradient { .. }
                | DisplayItem::ConicGradient { .. }
                | DisplayItem::PushClip { .. }
                | DisplayItem::PopClip
                | DisplayItem::PushTransform { .. }
                | DisplayItem::PopTransform
                | DisplayItem::PushScrollOffset { .. }
                | DisplayItem::PopScrollOffset
                | DisplayItem::Frame { .. }
                | DisplayItem::Text { .. } => out.push((item, groups.clone())),
            }
        }
        assert!(groups.is_empty(), "unclosed opacity group");
        out.into_iter()
    }

    /// Inspect a fixture that expects no opacity groups around its commands.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn ungrouped_items(&self) -> impl Iterator<Item = &DisplayItem> {
        self.grouped_items().map(|(item, groups)| {
            assert!(
                groups.is_empty(),
                "unexpected groups {groups:?} around {item:?}"
            );
            item
        })
    }

    /// Returns the number of display items.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `true` if the display list has no items.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Patch every occurrence of one scroll container, including those reopened after fixed boxes.
    ///
    /// This is the fast path for scroll-only updates: the display list
    /// structure (including fixed-element exclusion pairs) is preserved,
    /// and only the scroll offset values are updated in place.
    pub fn update_scroll_offset(
        &mut self,
        target: Option<elidex_ecs::Entity>,
        scroll_offset: Vector,
    ) {
        debug_assert!(scroll_offset.is_finite(), "scroll offset must be finite");
        for item in &mut self.0 {
            if let DisplayItem::PushScrollOffset {
                owner,
                scroll_offset: so,
            } = item
            {
                if *owner == target {
                    *so = scroll_offset;
                }
            }
        }
    }
}

/// Multi-page display list for paged media output.
///
/// Each element of `pages` is a complete [`DisplayList`] for one printed
/// page, including margin box content. The `page_size` is the physical
/// page dimensions (before margins).
#[derive(Clone, Debug)]
pub struct PagedDisplayList {
    /// One display list per page, in page order.
    pub pages: Vec<DisplayList>,
    /// Physical page size in pixels.
    pub page_size: Size,
}

impl PagedDisplayList {
    /// Returns the total number of pages.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Returns `true` if there are no pages.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }
}

#[cfg(test)]
/// Contents of a simple page with no propagated canvas paint.
pub(crate) fn viewport_items(list: &DisplayList) -> &[DisplayItem] {
    let [DisplayItem::PushScrollOffset {
        owner: None,
        scroll_offset,
    }, items @ .., DisplayItem::PopScrollOffset] = list.0.as_slice()
    else {
        panic!("missing viewport translation: {list:?}");
    };
    assert_eq!(*scroll_offset, Vector::<f32>::ZERO);
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_display_list() {
        let dl = DisplayList::default();
        assert!(dl.0.is_empty());
    }

    #[test]
    fn push_solid_rect() {
        let mut dl = DisplayList::default();
        dl.0.push(DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 100.0, 50.0),
            color: CssColor::RED,
        });
        assert_eq!(dl.0.len(), 1);
    }

    #[test]
    fn push_scroll_offset() {
        let mut dl = DisplayList::default();
        dl.push(DisplayItem::PushScrollOffset {
            owner: None,
            scroll_offset: Vector::new(10.0, 20.0),
        });
        assert_eq!(dl.len(), 1);
        assert!(matches!(
            dl.iter().next(),
            Some(DisplayItem::PushScrollOffset {
                scroll_offset, ..
            }) if (scroll_offset.x - 10.0).abs() < f32::EPSILON && (scroll_offset.y - 20.0).abs() < f32::EPSILON
        ));
    }

    #[test]
    fn update_scroll_offset_patches() {
        let mut dl = DisplayList::default();
        dl.push(DisplayItem::PushScrollOffset {
            owner: None,
            scroll_offset: Vector::<f32>::ZERO,
        });
        dl.push(DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            color: CssColor::RED,
        });
        dl.push(DisplayItem::PopScrollOffset);
        // A second PushScrollOffset (e.g. from fixed re-push).
        dl.push(DisplayItem::PushScrollOffset {
            owner: None,
            scroll_offset: Vector::<f32>::ZERO,
        });
        dl.push(DisplayItem::PopScrollOffset);

        dl.update_scroll_offset(None, Vector::new(50.0, 100.0));

        let pushes: Vec<_> = dl
            .iter()
            .filter_map(|item| match item {
                DisplayItem::PushScrollOffset { scroll_offset, .. } => Some(*scroll_offset),
                _ => None,
            })
            .collect();
        assert_eq!(pushes.len(), 2);
        for p in pushes {
            assert!((p.x - 50.0).abs() < f32::EPSILON);
            assert!((p.y - 100.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn update_scroll_offset_noop() {
        let mut dl = DisplayList::default();
        dl.push(DisplayItem::SolidRect {
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
            color: CssColor::RED,
        });
        // No PushScrollOffset items — should not panic.
        dl.update_scroll_offset(None, Vector::new(10.0, 20.0));
        assert_eq!(dl.len(), 1);
    }
}
