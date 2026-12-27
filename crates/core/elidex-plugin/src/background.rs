//! Background layer types for CSS Backgrounds Level 3.
//!
//! These types represent fully resolved (computed) background layer values.
//! Parse-stage gradient values live in [`CssValue::Gradient`](crate::CssValue).

use crate::{CssColor, Size};

/// Shared specified and computed conversions for background geometry.
pub mod geometry;

/// A resolved background image for a single layer.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum BackgroundImage {
    /// No background image.
    #[default]
    None,
    /// A URL reference to an external image.
    Url(String),
    /// A resolved linear gradient.
    LinearGradient(LinearGradient),
    /// A resolved radial gradient.
    RadialGradient(RadialGradient),
    /// A resolved conic gradient.
    ConicGradient(ConicGradient),
}

/// A resolved linear gradient.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    /// Gradient line angle in degrees (0 = to top, 90 = to right).
    pub angle: f32,
    /// Resolved color stops with normalized positions (0.0–1.0).
    pub stops: Vec<ColorStop>,
    /// Whether this is a repeating gradient.
    pub repeating: bool,
}

/// A resolved radial gradient.
#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    /// Center relative to the gradient box (CSS Images 3 §3.2 and Images 4 §3.3).
    pub center: BgPosition,
    /// Horizontal and vertical radii in pixels.
    pub radii: Size,
    /// Resolved color stops with normalized positions (0.0–1.0).
    pub stops: Vec<ColorStop>,
    /// Whether this is a repeating gradient.
    pub repeating: bool,
}

/// A resolved conic gradient.
#[derive(Clone, Debug, PartialEq)]
pub struct ConicGradient {
    /// Center relative to the gradient box (CSS Images 3 §3.2 and Images 4 §3.3).
    pub center: BgPosition,
    /// Start angle in degrees.
    pub start_angle: f32,
    /// End angle in degrees (typically `start_angle + 360.0`).
    pub end_angle: f32,
    /// Resolved angular color stops with positions in degrees.
    pub stops: Vec<ColorStop>,
    /// Whether this is a repeating gradient.
    pub repeating: bool,
}

/// A resolved color stop in a gradient.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorStop {
    /// None preserves currentcolor until paint, including across inheritance
    /// (CSS Color 4 §§6.4, 15.5). Transparent is an explicit color.
    pub color: Option<CssColor>,
    /// Position along the gradient line (0.0–1.0 for linear/radial, degrees for conic).
    pub position: f32,
}

/// Background position for a single layer.
#[derive(Clone, Debug, PartialEq)]
pub struct BgPosition {
    /// Horizontal position.
    pub x: BgPositionAxis,
    /// Vertical position.
    pub y: BgPositionAxis,
}

impl BgPosition {
    /// The default center for radial and conic gradients.
    pub const CENTER: Self = Self {
        x: BgPositionAxis::Percentage(50.),
        y: BgPositionAxis::Percentage(50.),
    };
}

impl Default for BgPosition {
    fn default() -> Self {
        Self {
            x: BgPositionAxis::Percentage(0.0),
            y: BgPositionAxis::Percentage(0.0),
        }
    }
}

/// A single axis of a background position.
#[derive(Clone, Debug, PartialEq)]
pub enum BgPositionAxis {
    /// Length in pixels.
    Length(f32),
    /// Percentage (0.0 = start, 100.0 = end).
    Percentage(f32),
    /// Percentage of the used basis plus an absolute offset in CSS pixels.
    Mixed { percent: f32, px: f32 },
    /// Comparison pending the signed image offset or size basis.
    Deferred(crate::css_resolve::MixedLength),
}

/// Background size for a single layer.
#[derive(Clone, Debug, PartialEq)]
pub enum BgSize {
    /// Scale to cover the entire painting area.
    Cover,
    /// Scale to fit within the painting area.
    Contain,
    /// Explicit size `(width, height)`. `None` = `auto`.
    Explicit(Option<BgSizeDimension>, Option<BgSizeDimension>),
}

impl Default for BgSize {
    fn default() -> Self {
        Self::Explicit(None, None) // auto auto
    }
}

/// Size and position have the same computed length-percentage representation.
pub type BgSizeDimension = BgPositionAxis;

/// Background repeat for a single layer.
#[derive(Clone, Debug, PartialEq)]
pub struct BgRepeat {
    /// Horizontal repeat mode.
    pub x: BgRepeatAxis,
    /// Vertical repeat mode.
    pub y: BgRepeatAxis,
}

impl Default for BgRepeat {
    fn default() -> Self {
        Self {
            x: BgRepeatAxis::Repeat,
            y: BgRepeatAxis::Repeat,
        }
    }
}

/// Repeat mode for a single axis.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum BgRepeatAxis {
    /// Tile the image (default).
    #[default]
    Repeat,
    /// Do not tile.
    NoRepeat,
    /// Space tiles evenly (no clipping).
    Space,
    /// Round tile count and resize to fill.
    Round,
}

/// Box area for background-origin and background-clip.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum BoxArea {
    /// Border box.
    BorderBox,
    /// Padding box (default for origin).
    #[default]
    PaddingBox,
    /// Content box.
    ContentBox,
}

/// Background attachment.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum BgAttachment {
    /// Scrolls with the element (default).
    #[default]
    Scroll,
    /// Fixed relative to the viewport.
    Fixed,
    /// Scrolls with the element's content.
    Local,
}

/// Nonempty comma-separated values of one background longhand.
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundList<T>(std::sync::Arc<[T]>);

impl<T> BackgroundList<T> {
    /// Construct one longhand value.
    #[must_use]
    pub fn single(value: T) -> Self {
        Self(std::sync::Arc::new([value]))
    }
    /// Reject an empty list so used-layer matching always has a valid divisor.
    pub fn from_values(values: impl Iterator<Item = T>) -> Option<Self> {
        let items: std::sync::Arc<[T]> = values.collect();
        (!items.is_empty()).then_some(Self(items))
    }
    #[must_use]
    pub fn values(&self) -> &[T] {
        &self.0
    }
    fn at(&self, i: usize) -> &T {
        &self.0[i % self.0.len()]
    }
}

/// CSS Backgrounds 3 §2.1. Match lists only for painting, never for serialization.
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundLists {
    pub images: BackgroundList<BackgroundImage>,
    pub positions: BackgroundList<BgPosition>,
    pub sizes: BackgroundList<BgSize>,
    pub repeats: BackgroundList<BgRepeat>,
    pub origins: BackgroundList<BoxArea>,
    pub clips: BackgroundList<BoxArea>,
    pub attachments: BackgroundList<BgAttachment>,
}

impl BackgroundLists {
    #[must_use]
    pub fn initial() -> &'static Self {
        static INITIAL: std::sync::LazyLock<BackgroundLists> =
            std::sync::LazyLock::new(|| BackgroundLists {
                images: BackgroundList::single(BackgroundImage::None),
                positions: BackgroundList::single(BgPosition::default()),
                sizes: BackgroundList::single(BgSize::default()),
                repeats: BackgroundList::single(BgRepeat::default()),
                origins: BackgroundList::single(BoxArea::PaddingBox),
                clips: BackgroundList::single(BoxArea::BorderBox),
                attachments: BackgroundList::single(BgAttachment::Scroll),
            });
        &INITIAL
    }
    /// CSS Backgrounds 3 §2.2 includes even a final none image.
    #[must_use]
    pub fn color_clip(&self) -> BoxArea {
        *self.clips.at(self.images.values().len() - 1)
    }
    /// Iterate in declaration order without expanding shorter lists.
    pub fn layers(
        &self,
    ) -> impl DoubleEndedIterator<Item = BackgroundLayer<'_>> + ExactSizeIterator {
        self.images
            .values()
            .iter()
            .enumerate()
            .map(|(i, image)| BackgroundLayer {
                image,
                position: self.positions.at(i),
                size: self.sizes.at(i),
                repeat: self.repeats.at(i),
                origin: *self.origins.at(i),
                clip: *self.clips.at(i),
                attachment: *self.attachments.at(i),
            })
    }
}

/// A borrowed view of one used layer, indexed by its original image slot.
#[derive(Debug)]
pub struct BackgroundLayer<'a> {
    pub image: &'a BackgroundImage,
    pub position: &'a BgPosition,
    pub size: &'a BgSize,
    pub repeat: &'a BgRepeat,
    pub origin: BoxArea,
    pub clip: BoxArea,
    pub attachment: BgAttachment,
}
