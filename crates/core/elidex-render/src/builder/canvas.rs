//! Screen canvas backgrounds (CSS Backgrounds 3 §2.11).
use super::paint::{apply_opacity, background_layer};
use crate::display_list::{DisplayItem, DisplayList};
use elidex_ecs::{BackgroundImages, BoxFragment, EcsDom, Entity};
use elidex_layout::ScreenViewport;
use elidex_plugin::{
    background::{BackgroundImage, BgAttachment},
    ComputedStyle, Display, EdgeSizes, Point, Rect, Vector,
};

/// Select one source for color and images, and return it so the walk skips
/// its box background. A missing resource does not turn a URL into none.
pub(super) fn paint(dom: &EcsDom, scroll: Option<Vector>, dl: &mut DisplayList) -> Option<Entity> {
    let document = dom.document_root()?;
    let viewport = dom.world().get::<&ScreenViewport>(document).ok()?.0;
    let root = dom.first_element_child(document)?;
    let root_style = dom.world().get::<&ComputedStyle>(root).ok()?;
    if root_style.display == Display::None {
        return None;
    }
    let source = if root_style.background_color.a == 0
        && !has_image(&root_style)
        && dom.is_html_namespace(root)
        && dom.has_tag(root, "html")
    {
        std::iter::successors(dom.first_element_child(root), |&node| {
            dom.next_element_sibling(node)
        })
        .find(|&node| dom.is_html_namespace(node) && dom.has_tag(node, "body"))?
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
    let color = apply_opacity(style.background_color, root_style.opacity);
    if color.a > 0 {
        dl.push(DisplayItem::SolidRect {
            rect: viewport,
            color,
        });
    }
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
        let mut canvas = None;
        let resources = dom.world().get::<&BackgroundImages>(source).ok();
        for (i, layer) in style.backgrounds().layers().enumerate().rev() {
            // §2.8: fixed layers use the initial containing block for all origins.
            // Keep scroll out of tile coordinates. The shell patches only
            // PushScrollOffset on subsequent wheel events and on clamping.
            let (area, offset) = if layer.attachment == BgAttachment::Fixed {
                (&initial, None)
            } else if let Some(area) = &root_box {
                (area, scroll)
            } else {
                continue;
            };
            // Only walk the flat tree once, and never for a fixed layer,
            // a missing URL resource or an empty layer.
            let clip = || {
                if layer.attachment == BgAttachment::Fixed {
                    return Some(viewport);
                }
                Some(*canvas.get_or_insert_with(|| {
                    let extent = elidex_layout::content_extent(dom);
                    Rect::new(
                        0.,
                        0.,
                        viewport.size.width.max(extent.width),
                        viewport.size.height.max(extent.height),
                    )
                }))
            };
            let Some(item) = background_layer(
                &layer,
                i,
                area,
                [0.; 4],
                clip,
                root_style.color,
                root_style.opacity,
                resources.as_deref(),
                Vector::<f32>::ZERO,
            ) else {
                continue;
            };
            if let Some(scroll_offset) = offset {
                dl.push(DisplayItem::PushScrollOffset { scroll_offset });
            }
            dl.push(item);
            if offset.is_some() {
                dl.push(DisplayItem::PopScrollOffset);
            }
        }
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
