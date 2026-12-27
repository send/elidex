//! Natural dimensions for layout and bitmap lookup for paint.
use crate::{BackgroundImages, EcsDom, Entity, ImageData};

/// A CSS source element. Layer numbers belong to the source, even when
/// painting the canvas or a table cell on its behalf.
#[derive(Clone, Copy)]
pub struct BackgroundSource<'a> {
    dom: &'a EcsDom,
    entity: Entity,
}

impl BackgroundSource<'_> {
    /// Resolve one layer without changing the positions of missing layers.
    #[must_use]
    pub fn image(self, index: usize) -> Option<ImageData> {
        let layers = self
            .dom
            .world()
            .get::<&BackgroundImages>(self.entity)
            .ok()?;
        layers.layers.get(index)?.as_deref().cloned()
    }
}

impl EcsDom {
    /// Size of a ready image or canvas, including zero-sized bitmaps.
    #[must_use]
    pub fn image_dimensions(&self, entity: Entity) -> Option<(u32, u32)> {
        self.world()
            .get::<&ImageData>(entity)
            .ok()
            .map(|image| (image.width, image.height))
    }

    /// Share the current pixels with the display list.
    #[must_use]
    pub fn image_for_paint(&self, entity: Entity) -> Option<ImageData> {
        self.world()
            .get::<&ImageData>(entity)
            .ok()
            .map(|image| (*image).clone())
    }

    /// Select the source of a painted background.
    #[must_use]
    pub fn background_source(&self, entity: Entity) -> BackgroundSource<'_> {
        BackgroundSource { dom: self, entity }
    }
}
