//! Screen canvas backgrounds (CSS Backgrounds 3 §2.11).

use elidex_ecs::{BackgroundImages, EcsDom, Entity};
use elidex_layout::ScreenViewport;
use elidex_plugin::{
    background::{BackgroundImage, BgAttachment, BoxArea},
    ComputedStyle, CssColor, Display, LayoutBox, Point, Rect, Vector,
};

use super::paint::{emit_bg_layer, BackgroundArea};
use crate::display_list::{DisplayItem, DisplayList};

pub(super) struct Canvas {
    pub(super) source: Entity,
    root: Entity,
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
        if style.display == Display::None || (style.background_color.a == 0 && !has_image(&style)) {
            return None;
        }
        Some(Self {
            source,
            root,
            viewport: Rect::from_origin_size(Point::ZERO, viewport),
            color: style.background_color,
        })
    }

    /// A uniform fill outside the scroll transform covers every visible slice.
    pub(super) fn paint_color(&self, dl: &mut DisplayList) {
        if self.color.a > 0 {
            dl.push(DisplayItem::SolidRect {
                rect: self.viewport,
                color: self.color,
            });
        }
    }

    pub(super) fn paint_images(&self, dom: &EcsDom, scroll: Option<Vector>, dl: &mut DisplayList) {
        let Ok(style) = dom.world().get::<&ComputedStyle>(self.source) else {
            return;
        };
        if !has_image(&style) {
            return;
        }
        let images = dom.world().get::<&BackgroundImages>(self.source).ok();
        let root = dom.world().get::<&LayoutBox>(self.root).ok();
        // Wheel scrolling can update the existing transform in place. Include
        // overflow beyond the root's own box in the scrollable paint area.
        let mut bounds = self.viewport;
        for (_, (lb, computed)) in &mut dom
            .world()
            .query::<(Entity, (&LayoutBox, &ComputedStyle))>()
        {
            if computed.display != Display::None {
                bounds = bounds.union(&lb.border_box());
            }
        }
        for (index, layer) in style.backgrounds().layers().enumerate().rev() {
            if matches!(layer.image, BackgroundImage::None) {
                continue;
            }
            let fixed = layer.attachment == BgAttachment::Fixed;
            let position = if fixed {
                self.viewport
            } else {
                root.as_deref()
                    .map_or(self.viewport, |lb| match layer.origin {
                        BoxArea::ContentBox => lb.content,
                        BoxArea::PaddingBox => lb.padding_box(),
                        BoxArea::BorderBox => lb.border_box(),
                    })
            };
            let area = BackgroundArea {
                paint: if fixed { self.viewport } else { bounds },
                position,
            };
            let pause = scroll.filter(|_| fixed);
            if pause.is_some() {
                dl.push(DisplayItem::PopScrollOffset);
            }
            emit_bg_layer(
                &layer,
                index,
                area,
                1.,
                images.as_deref(),
                Vector::<f32>::ZERO,
                dl,
            );
            if let Some(scroll_offset) = pause {
                dl.push(DisplayItem::PushScrollOffset { scroll_offset });
            }
        }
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
