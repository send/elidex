//! Background sites in the published paint tree. The walk owns eligibility
//! (including fragment effects and table opacity), independently of pixels.

use elidex_ecs::{EcsDom, Entity};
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

/// Select URL sites for the given [`EcsDom::published_screen_generation`].
/// Return `None` for a stale screen. Every painted URL is selected, but an
/// empty clip or zero background size may still suppress a selected layer
/// (CSS Backgrounds 3 §§2.3, 2.9).
#[must_use]
pub fn background_uses(dom: &EcsDom, generation: u64) -> Option<Vec<BackgroundUse>> {
    if dom.published_screen_generation()? != generation {
        return None;
    }
    let mut uses = Vec::new();
    let _ = super::walk_output(
        dom,
        Output::Select(&mut uses),
        elidex_plugin::Vector::<f32>::ZERO,
    );
    Some(uses)
}

pub(crate) enum Output<'a> {
    Paint {
        font_db: &'a FontDatabase,
        caret_visible: bool,
    },
    Select(&'a mut Vec<BackgroundUse>),
}

impl<'a> Output<'a> {
    pub(super) fn fonts(&self) -> Option<&'a FontDatabase> {
        match self {
            Self::Paint { font_db, .. } => Some(font_db),
            Self::Select(_) => None,
        }
    }
    pub(super) fn layers(&mut self, site: BackgroundSite, source: Entity) -> Layers<'_> {
        match self {
            Self::Paint { .. } => Layers::default(),
            Self::Select(out) => Layers(Some((out, site, source))),
        }
    }
}

/// Dispatch each eligible layer to exactly one consumer. Canvas geometry can
/// exclude individual attachments, so dispatch after choosing its area.
#[derive(Default)]
pub(crate) struct Layers<'a>(Option<(&'a mut Vec<BackgroundUse>, BackgroundSite, Entity)>);

impl Layers<'_> {
    pub(super) fn painting(&self) -> bool {
        self.0.is_none()
    }

    pub(super) fn paint(&mut self, index: usize, layer: &BackgroundLayer<'_>) -> bool {
        let Some((out, site, source)) = &mut self.0 else {
            return true;
        };
        if matches!(layer.image, BackgroundImage::Url(_)) {
            out.push(BackgroundUse {
                site: *site,
                source: *source,
                index,
            });
        }
        false
    }
}
