//! The backgrounds of table rows and row groups, drawn by the cells (CSS Tables 3 §5.3.2).

use std::sync::Arc;

use elidex_ecs::BackgroundImages;
use elidex_plugin::background::{BackgroundImage, BackgroundLayer, BgRepeat, BgRepeatAxis};
use elidex_plugin::{BoxModel, ComputedStyle, Point, Rect, Size, Vector};

use super::{apply_opacity, emit_bg_layer, resolve_bg_position, resolve_bg_size};
use crate::display_list::{DisplayItem, DisplayList};

/// At most this many tiles of a gradient in one cell.
const MAX_TILES: usize = 10_000;

/// Draw the background of a table row or row group in one of its cells. The images are
/// positioned and sized on the box of the track; the cell shows what of them is in it.
/// A cell that spans rows also shows how they repeat below the row it starts in.
pub(crate) fn emit_track_background(
    track: &dyn BoxModel,
    cell: &dyn BoxModel,
    bg_images: Option<&BackgroundImages>,
    style: &ComputedStyle,
    background_color: elidex_plugin::CssColor,
    dl: &mut DisplayList,
) {
    let part = cell.border_box();
    let color = apply_opacity(background_color, style.opacity);
    if color.a > 0 {
        dl.push(DisplayItem::SolidRect { rect: part, color });
    }
    let Some(lists) = &style.background_lists else {
        return;
    };
    let area = track.padding_box();
    if area.size.width <= 0.0 || area.size.height <= 0.0 {
        return;
    }
    dl.push(DisplayItem::PushClip {
        rect: part,
        radii: [0.0; 4],
    });
    for (i, layer) in lists.layers().enumerate().rev() {
        if matches!(layer.image, BackgroundImage::Url(_)) {
            emit_image(&layer, i, area, part, style.opacity, bg_images, dl);
            continue;
        }
        // `emit_bg_layer` draws a gradient as one tile that is as large as the area.
        let xs = Axis::new(layer.repeat.x, 0.0, area.size.width, area.size.width);
        let ys = Axis::new(layer.repeat.y, 0.0, area.size.height, area.size.height);
        let from = part.origin - area.origin;
        let xs = xs.starts(from.x, part.size.width);
        let tiles = ys
            .starts(from.y, part.size.height)
            .into_iter()
            .flat_map(|y| xs.iter().map(move |&x| Vector::new(x, y)));
        for tile in tiles.take(MAX_TILES) {
            emit_bg_layer(
                &layer,
                i,
                Rect::from_origin_size(area.origin + tile, area.size),
                style.opacity,
                bg_images,
                Vector::<f32>::ZERO,
                dl,
            );
        }
    }
    dl.push(DisplayItem::PopClip);
}

/// Draw an image layer in `part`. The renderer repeats the tile.
fn emit_image(
    layer: &BackgroundLayer<'_>,
    index: usize,
    area: Rect,
    part: Rect,
    opacity: f32,
    bg_images: Option<&BackgroundImages>,
    dl: &mut DisplayList,
) {
    let Some(Some(image)) =
        bg_images.map(|images| images.layers.get(index).and_then(Option::as_ref))
    else {
        return;
    };
    if image.width == 0 || image.height == 0 {
        return;
    }
    let size = resolve_bg_size(layer.size, &area, image.width, image.height);
    if size.width <= 0.0 || size.height <= 0.0 {
        return;
    }
    let size = Size::new(
        rounded(layer.repeat.x, size.width, area.size.width),
        rounded(layer.repeat.y, size.height, area.size.height),
    );
    let first = resolve_bg_position(layer.position, &area, size);
    let from = part.origin - area.origin;
    let xs = Axis::new(layer.repeat.x, first.x, size.width, area.size.width);
    let ys = Axis::new(layer.repeat.y, first.y, size.height, area.size.height);
    let (repeat_x, x, gap_x) = xs.in_part(from.x);
    let (repeat_y, y, gap_y) = ys.in_part(from.y);
    dl.push(DisplayItem::Image {
        painting_area: part,
        pixels: Arc::clone(&image.pixels),
        image_width: image.width,
        image_height: image.height,
        position: Point::new(x, y),
        size,
        repeat: BgRepeat {
            x: repeat_x,
            y: repeat_y,
        },
        gap: Size::new(gap_x, gap_y),
        opacity,
    });
}

/// The size of a tile: `round` changes it so that a whole number of tiles fills the area
/// (CSS Backgrounds 3 §2.4).
fn rounded(repeat: BgRepeatAxis, tile: f32, area: f32) -> f32 {
    if repeat == BgRepeatAxis::Round {
        area / (area / tile).round().max(1.0)
    } else {
        tile
    }
}

/// The tiles of a layer along one axis, measured from the start of the positioning area.
struct Axis {
    /// Start of a tile.
    first: f32,
    tile: f32,
    /// From the start of a tile to that of the next one, if they repeat.
    period: Option<f32>,
}

impl Axis {
    fn new(repeat: BgRepeatAxis, position: f32, tile: f32, area: f32) -> Self {
        let (first, period) = match repeat {
            BgRepeatAxis::NoRepeat => (position, None),
            BgRepeatAxis::Repeat | BgRepeatAxis::Round => (position, Some(tile)),
            BgRepeatAxis::Space => {
                let count = (area / tile).floor();
                if count >= 2.0 {
                    (0.0, Some(tile + (area - tile * count) / (count - 1.0)))
                } else {
                    (position, None)
                }
            }
        };
        Self {
            first,
            tile,
            period,
        }
    }

    /// The start of each tile that is in the part that begins at `from` and is `len` long.
    fn starts(&self, from: f32, len: f32) -> Vec<f32> {
        let Some(period) = self.period else {
            return vec![self.first];
        };
        let before = ((from - self.first) / period).floor();
        (0..MAX_TILES)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)] // at most MAX_TILES
                let index = index as f32;
                self.first + (before + index) * period
            })
            .skip_while(|start| start + self.tile <= from)
            .take_while(|start| *start < from + len)
            .collect()
    }

    /// The same tiles as one display item of the part that begins at `from`: how it
    /// repeats there, where a tile starts, and the space between two tiles.
    fn in_part(&self, from: f32) -> (BgRepeatAxis, f32, f32) {
        match self.period {
            Some(period) => (
                BgRepeatAxis::Repeat,
                (self.first - from).rem_euclid(period),
                period - self.tile,
            ),
            None => (BgRepeatAxis::NoRepeat, self.first - from, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starts(repeat: BgRepeatAxis, position: f32, tile: f32, part: (f32, f32)) -> Vec<f32> {
        Axis::new(repeat, position, tile, 100.0).starts(part.0, part.1)
    }

    #[test]
    fn a_part_gets_only_the_tiles_that_are_in_it() {
        let repeat = BgRepeatAxis::Repeat;
        assert_eq!(starts(repeat, 0.0, 10.0, (50.0, 20.0)), [50.0, 60.0]);
        assert_eq!(starts(repeat, 5.0, 10.0, (50.0, 20.0)), [45.0, 55.0, 65.0]);
        // Below the area, where a cell spans into the next row.
        assert_eq!(starts(repeat, 0.0, 100.0, (0.0, 150.0)), [0.0, 100.0]);
        assert_eq!(
            starts(BgRepeatAxis::NoRepeat, 0.0, 100.0, (0.0, 150.0)),
            [0.0]
        );
    }

    #[test]
    fn spaced_tiles_keep_the_gap_of_the_whole_area() {
        // Three tiles of 30 in 100 leave two gaps of 5.
        let space = BgRepeatAxis::Space;
        assert_eq!(starts(space, 7.0, 30.0, (0.0, 100.0)), [0.0, 35.0, 70.0]);
        assert_eq!(starts(space, 7.0, 30.0, (40.0, 20.0)), [35.0]);
    }

    #[test]
    fn one_item_draws_all_tiles() {
        let in_part =
            |repeat, position, tile, from| Axis::new(repeat, position, tile, 100.0).in_part(from);
        let repeat = BgRepeatAxis::Repeat;
        assert_eq!(in_part(repeat, 3.0, 10.0, 50.0), (repeat, 3.0, 0.0));
        assert_eq!(
            in_part(BgRepeatAxis::NoRepeat, 3.0, 10.0, 50.0),
            (BgRepeatAxis::NoRepeat, -47.0, 0.0)
        );
        // Two gaps of 5: in the part from 40 on, the tile of 35 is at -5, the next at 30.
        assert_eq!(
            in_part(BgRepeatAxis::Space, 7.0, 30.0, 40.0),
            (repeat, 30.0, 5.0)
        );
        // Without gaps.
        assert_eq!(
            in_part(BgRepeatAxis::Space, 7.0, 25.0, 0.0),
            (repeat, 0.0, 0.0)
        );
        assert!((rounded(BgRepeatAxis::Round, 30.0, 100.0) - 100.0 / 3.0).abs() < 0.001);
    }
}
