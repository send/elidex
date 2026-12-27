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

/// Select on the current screen or in a single already laid-out page.
/// Page selection neither paginates nor advances document counters.
#[derive(Clone, Copy, Debug)]
pub enum BackgroundOutput {
    /// The generation from [`EcsDom::published_screen_generation`].
    Screen(u64),
    /// Layout generation of the current page.
    Page(u32),
}

/// Return the URL sites visited by paint, or `None` for a stale screen.
/// No resource lookup, registration or request is needed to select a layer.
#[must_use]
pub fn background_uses(
    dom: &EcsDom,
    fonts: &FontDatabase,
    output: BackgroundOutput,
) -> Option<Vec<BackgroundUse>> {
    let page = match output {
        BackgroundOutput::Screen(generation) => {
            if dom.published_screen_generation()? != generation {
                return None;
            }
            None
        }
        BackgroundOutput::Page(generation) => Some(generation),
    };
    let mut uses = Vec::new();
    let _ = super::walk_output(
        dom,
        fonts,
        false,
        elidex_plugin::Vector::<f32>::ZERO,
        Some(&mut uses),
        page,
    );
    Some(uses)
}

/// Dispatch each eligible layer to exactly one consumer. Canvas geometry can
/// exclude individual attachments, so dispatch after choosing its area.
pub(crate) enum Layers<'a> {
    Paint,
    Select(&'a mut Vec<BackgroundUse>, BackgroundSite, Entity),
}

impl<'a> Layers<'a> {
    pub(super) fn at(
        uses: Option<&'a mut Vec<BackgroundUse>>,
        site: BackgroundSite,
        source: Entity,
    ) -> Self {
        match uses {
            Some(out) => Self::Select(out, site, source),
            None => Self::Paint,
        }
    }

    pub(super) fn painting(&self) -> bool {
        matches!(self, Self::Paint)
    }

    pub(super) fn paint(&mut self, index: usize, layer: &BackgroundLayer<'_>) -> bool {
        let Self::Select(out, site, source) = self else {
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
