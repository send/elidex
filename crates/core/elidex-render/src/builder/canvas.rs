//! Screen canvas backgrounds (CSS Backgrounds 3 §2.11).
use super::backgrounds::{BackgroundSite, Output};
use super::paint::background_layer;
use crate::display_list::{DisplayItem, DisplayList};
use elidex_ecs::{BoxFragment, EcsDom, Entity};
use elidex_layout::ScreenViewport;
use elidex_plugin::{
    background::{BackgroundImage, BgAttachment},
    ComputedStyle, Display, EdgeSizes, Point, Rect, Vector,
};

/// Select one source for color and images, and return it so the walk skips
/// its box background. A missing resource does not turn a URL into none.
pub(super) fn paint(
    dom: &EcsDom,
    scroll: Vector,
    dl: &mut DisplayList,
    output: &mut Output,
) -> Option<Entity> {
    let document = dom.document_root()?;
    let viewport = dom.world().get::<&ScreenViewport>(document).ok()?.0;
    let root = dom.first_element_child(document)?;
    let root_style = dom.world().get::<&ComputedStyle>(root).ok()?;
    if root_style.display == Display::None {
        return None;
    }
    let source = if root_style.background_color.a == 0
        && !has_image(&root_style)
        && dom.matches_element_name(root, elidex_ecs::ElementNameQuery::Html("html"))
    {
        std::iter::successors(dom.first_element_child(root), |&node| {
            dom.next_element_sibling(node)
        })
        .find(|&node| dom.matches_element_name(node, elidex_ecs::ElementNameQuery::Html("body")))?
    } else {
        root
    };
    let style = dom.world().get::<&ComputedStyle>(source).ok()?;
    if style.display == Display::None {
        return None;
    }
    let images = has_image(&style);
    if !images && style.background_color.a == 0 {
        return None;
    }
    let viewport = Rect::from_origin_size(Point::ZERO, viewport);
    // Compositing 1 §8.3: the canvas belongs to the root group even
    // when the body supplies the background.
    let color = style.background_color;
    let mut layers = output.layers(BackgroundSite::Canvas, source);
    if color.a > 0 {
        dl.push(DisplayItem::SolidRect {
            rect: viewport,
            color,
        });
    }
    let mut checked_all = true;
    if images {
        // §2.11.1–2: keep the source's layer indices and resources, but
        // position on the root and paint across the entire visible canvas.
        let root_box = dom
            .screen_geometry()
            .and_then(|g| g.principal_fragment(root));
        let initial = BoxFragment {
            content: viewport,
            padding: EdgeSizes::default(),
            border: EdgeSizes::default(),
            margin: EdgeSizes::default(),
            first_baseline: None,
        };
        let extent = elidex_layout::screen_content_extent(dom);
        let canvas = Rect::new(
            0.,
            0.,
            viewport.size.width.max(extent.width),
            viewport.size.height.max(extent.height),
        );
        let resources = dom.background_source(source);
        for (i, layer) in style.backgrounds().layers().enumerate().rev() {
            // §2.8: fixed layers use the initial containing block for all origins.
            // Keep scroll out of tile coordinates. The shell patches only
            // PushScrollOffset on subsequent wheel events and on clamping.
            let (area, clip, offset) = if layer.attachment == BgAttachment::Fixed {
                (&initial, viewport, None)
            } else if let Some(area) = &root_box {
                (area, canvas, Some(scroll))
            } else {
                checked_all = false;
                continue;
            };
            layers.record(i, &layer);
            let Some(item) = background_layer(
                &layer,
                i,
                area,
                [0.; 4],
                Some(super::paint::LayerPart::Destination(clip)),
                root_style.color,
                Some(resources),
                Vector::<f32>::ZERO,
            ) else {
                continue;
            };
            if let Some(scroll_offset) = offset {
                dl.push(DisplayItem::PushScrollOffset {
                    owner: None,
                    scroll_offset,
                });
            }
            dl.push(item);
            if offset.is_some() {
                dl.push(DisplayItem::PopScrollOffset);
            }
        }
    }
    if checked_all {
        layers.checked_all();
    }
    Some(source)
}

fn has_image(style: &ComputedStyle) -> bool {
    style.background_lists.as_ref().is_some_and(|lists| {
        lists
            .images
            .values()
            .iter()
            .any(|img| !matches!(img, BackgroundImage::None))
    })
}
