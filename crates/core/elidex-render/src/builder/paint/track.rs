//! The backgrounds of table rows and row groups, drawn by the cells (CSS Tables 3 §5.3.2).

use elidex_ecs::BackgroundSource;

use elidex_plugin::{BoxModel, ComputedStyle, Vector};

use super::background_layer;
use crate::display_list::{DisplayItem, DisplayList};

/// Draw the background of a table row or row group in one of its cells. The images are
/// positioned and sized on the box of the track; the cell shows what of them is in it.
/// A cell that spans rows also shows how they repeat below the row it starts in.
pub(crate) fn emit_track_background(
    track: &dyn BoxModel,
    cell: &dyn BoxModel,
    bg_images: Option<BackgroundSource<'_>>,
    style: &ComputedStyle,
    dl: &mut DisplayList,
    mut layers: super::super::backgrounds::Layers,
) {
    let part = cell.border_box();
    let color = style.background_color;
    if layers.painting() && color.a > 0 {
        dl.push(DisplayItem::SolidRect { rect: part, color });
    }
    let Some(lists) = &style.background_lists else {
        return;
    };
    for (i, layer) in lists.layers().enumerate().rev() {
        if !layers.paint(i, &layer) {
            continue;
        }
        if let Some(item) = background_layer(
            &layer,
            i,
            track,
            [0.; 4],
            Some(part),
            style.color,
            bg_images,
            Vector::<f32>::ZERO,
        ) {
            dl.push(item);
        }
    }
}
