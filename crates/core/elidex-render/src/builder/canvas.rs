//! Screen canvas backgrounds (CSS Backgrounds 3 §2.11).
use super::paint::{apply_opacity, emit_bg_layer};
use crate::display_list::{DisplayItem, DisplayList};
use elidex_ecs::{BackgroundImages, BoxFragment, EcsDom, Entity};
use elidex_layout::ScreenViewport;
use elidex_plugin::{
    background::{BackgroundImage, BgAttachment},
    ComputedStyle, Display, EdgeSizes, Point, Rect, Vector,
};

/// Select one source for color and images, and return it so the walk skips
/// its box background. A missing resource does not turn a URL into none.
pub(super) fn paint(dom: &EcsDom, scroll: Vector, dl: &mut DisplayList) -> Option<Entity> {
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
        let resources = dom.world().get::<&BackgroundImages>(source).ok();
        for (i, layer) in style.backgrounds().layers().enumerate().rev() {
            // Before PushScrollOffset: translate only scrolling layers.
            // §2.8: fixed layers use the initial containing block for all origins.
            let (area, offset) = if layer.attachment == BgAttachment::Fixed {
                (&initial, Vector::<f32>::ZERO)
            } else if let Some(area) = &root_box {
                (area, -scroll)
            } else {
                continue;
            };
            emit_bg_layer(
                &layer,
                i,
                area,
                [0.; 4],
                Some(viewport),
                root_style.color,
                root_style.opacity,
                resources.as_deref(),
                offset,
                dl,
            );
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
