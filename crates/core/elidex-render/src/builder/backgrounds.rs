//! Background sites in the published paint tree. The walk owns eligibility
//! (including fragment effects and table opacity), independently of pixels.

use elidex_ecs::Entity;
use elidex_plugin::background::{BackgroundImage, BackgroundLayer};
use elidex_text::FontDatabase;

/// The destination of one layer. Several destinations can share a source.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum BackgroundSite {
    /// Propagated to the viewport (CSS Backgrounds 3 §2.11).
    Canvas,
    /// Zero-based fragment of the source box in this walk.
    Fragment(usize),
    /// A row or row group seen through this cell (CSS Tables 3 §5.3.2).
    Cell(Entity),
}

/// One URL layer, whether or not its document entry has pixels.
/// Reconcile the union of (source, index) across sites before releasing uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct BackgroundUse {
    /// Destination in the selected publication.
    pub site: BackgroundSite,
    /// Entity supplying the computed background.
    pub source: Entity,
    /// Original CSS image slot, including intervening gradients and none.
    pub index: usize,
}

/// URL layers visited during one display-list build. An empty clip or
/// zero background size may suppress the pixels (CSS Backgrounds 3 §§2.3, 2.9).
#[derive(Default)]
pub struct BackgroundUses {
    pub(super) generation: Option<u64>,
    pub(super) incomplete: bool,
    pub(super) short_of_space: bool,
    pub(super) sites: Vec<BackgroundUse>,
    pub(super) checked: Vec<Entity>,
}

impl BackgroundUses {
    /// Borrow a complete selection only for the publication that produced it.
    #[must_use]
    pub fn sites(&self, generation: u64) -> Option<&[BackgroundUse]> {
        (self.generation == Some(generation) && !self.incomplete).then_some(&self.sites)
    }

    /// Another walk of this publication cannot extend a depth-only selection.
    /// It still does not authorize releasing unseen layers.
    #[must_use]
    pub fn depth_limited(&self, generation: u64) -> bool {
        self.generation == Some(generation) && self.incomplete && !self.short_of_space
    }

    /// Sites paired with this list, including those in an incomplete walk.
    /// The second slice names sources checked in full during a partial walk,
    /// even if no URL remains. A complete list covers the entire document.
    #[must_use]
    pub fn visited_sites(&self, generation: u64) -> Option<(&[BackgroundUse], &[Entity])> {
        (self.generation == Some(generation)).then_some((&self.sites, &self.checked))
    }
}

pub(crate) struct Output<'a> {
    pub(super) font_db: &'a FontDatabase,
    pub(super) caret_visible: bool,
    pub(super) sites: Option<&'a mut BackgroundUses>,
}

impl Output<'_> {
    pub(super) fn layers(&mut self, site: BackgroundSite, source: Entity) -> Layers<'_> {
        Layers(self.sites.as_deref_mut().map(|out| (out, site, source)))
    }
}

/// Record each eligible layer at the point of paint, after choosing its area.
#[derive(Default)]
pub(crate) struct Layers<'a>(Option<(&'a mut BackgroundUses, BackgroundSite, Entity)>);

impl Layers<'_> {
    pub(super) fn checked_all(&mut self) {
        if let Some((out, _, source)) = &mut self.0 {
            out.checked.push(*source);
        }
    }

    pub(super) fn record(&mut self, index: usize, layer: &BackgroundLayer<'_>) {
        let Some((out, site, source)) = &mut self.0 else {
            return;
        };
        if matches!(layer.image, BackgroundImage::Url(_)) {
            out.sites.push(BackgroundUse {
                site: *site,
                source: *source,
                index,
            });
        }
    }
}
