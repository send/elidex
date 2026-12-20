//! Screen canvas backgrounds (CSS Backgrounds 3 §2.11).
//! #11-background-gradient-layer-geometry will move image layers onto the canvas.

use crate::display_list::{DisplayItem, DisplayList};
use elidex_ecs::{EcsDom, Entity};
use elidex_layout::ScreenViewport;
use elidex_plugin::{background::BackgroundImage, ComputedStyle, CssColor, Display, Point, Rect};

pub(super) struct Canvas {
    pub(super) source: Entity,
    viewport: Rect,
    color: CssColor,
}

impl Canvas {
    /// §2.11.2 uses the first direct HTML body, even when that body is hidden.
    /// A missing image resource does not make a computed URL into none.
    pub(super) fn select(dom: &EcsDom) -> Option<Self> {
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
        if style.display == Display::None || style.background_color.a == 0 {
            return None;
        }
        Some(Self {
            source,
            viewport: Rect::from_origin_size(Point::ZERO, viewport),
            // Compositing 1 §8.3: the canvas belongs to the root group even
            // when the body supplies the color. This fill precedes the root walk.
            color: super::apply_opacity(style.background_color, root_style.opacity),
        })
    }

    /// A uniform fill outside the scroll transform covers every visible slice.
    pub(super) fn paint_color(&self, dl: &mut DisplayList) {
        if self.color.a == 0 {
            return;
        }
        dl.push(DisplayItem::SolidRect {
            rect: self.viewport,
            color: self.color,
        });
    }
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
