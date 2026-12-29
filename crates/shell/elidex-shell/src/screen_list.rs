//! The display list of a page: when it is current, and how it is made.

use std::sync::Arc;

#[cfg(test)]
use elidex_render::DisplayList;

use crate::animation::{apply_active_animations, capture_before_change};
use crate::screen::{self, FrameDuties, Screen};
use crate::PipelineResult;

// Inputs to the list, even for a fresh pass an animation prevents retaining.
pub(super) struct BackgroundFrame {
    sites: elidex_render::BackgroundUses,
    states: screen::Snapshot<elidex_ecs::ElementState, elidex_ecs::ElementState>,
    pub(super) selected: bool,
    authored: u64,
    generated: u64,
    base: Option<url::Url>,
}

impl PipelineResult {
    pub(super) fn background_inputs_changed(&self) -> bool {
        self.background_frame.as_ref().is_some_and(|frame| {
            frame.authored != self.dom.authored_revision()
                || !frame.states.matches(&self.dom)
                || frame
                    .base
                    .as_ref()
                    .is_some_and(|base| !screen::same_base(base, &self.api_base_url()))
        })
    }

    pub(super) fn background_current(&self) -> bool {
        self.background_frame.as_ref().is_some_and(|frame| {
            frame.generated == self.dom.generated_revision()
                && self
                    .dom
                    .published_screen_generation()
                    .and_then(|g| frame.sites.sites(g))
                    .is_some()
                && !self.background_inputs_changed()
        })
    }

    // Like a geometry read: no transition starts, observers or new clock sample.
    pub(super) fn refresh_background_layout(&mut self) {
        let screen = Screen::from(&*self);
        if let Some(overflow) = screen.open_overflow(&self.dom) {
            self.viewport_overflow = overflow;
        } else {
            capture_before_change(&mut self.dom, self.document);
            let pass = screen.begin(&mut self.dom, &mut self.animation_engine, FrameDuties::Open);
            self.viewport_overflow = pass.overflow;
            apply_active_animations(self);
            let _ = pass.finish(&mut self.dom);
        }
    }

    pub(super) fn select_backgrounds(&mut self) {
        let Some(requests) = &mut self.backgrounds else {
            return;
        };
        let Some(frame) = &mut self.background_frame else {
            return;
        };
        if frame.selected && !self.dom.has_background_releases(self.document) {
            return;
        }
        let Some(sites) = self
            .dom
            .published_screen_generation()
            .and_then(|g| frame.sites.sites(g))
        else {
            return;
        };
        frame.selected = true;
        let changes = self.dom.reconcile_backgrounds(
            self.document,
            sites.iter().map(|site| (site.source, site.index)),
        );
        let repaint = changes.repaint;
        requests.update(changes);
        if repaint {
            // A changed layer can already have pixels, e.g. a shared parsed image.
            self.rebuild_screen_list();
        }
    }

    pub(super) fn rebuild_screen_list(&mut self) {
        let (list, sites) = elidex_render::build_screen_list(
            &self.dom,
            &self.font_db,
            self.caret_visible,
            self.scroll_offset(),
        );
        self.display_list = Arc::new(list);
        if self.backgrounds.is_some() {
            if self.background_current() {
                return;
            }
            self.background_frame = Some(Box::new(BackgroundFrame {
                states: screen::Snapshot::read(&self.dom, |state| *state),
                selected: false,
                sites,
                authored: self.dom.authored_revision(),
                generated: self.dom.generated_revision(),
                base: elidex_style::uses_document_base(&self.dom, self.document)
                    .then(|| self.api_base_url()),
            }));
        }
    }

    /// Paint without publishing. The reuse check can replay this part alone.
    #[cfg(test)]
    pub(super) fn paint_screen_list(&self) -> Arc<DisplayList> {
        Arc::new(elidex_render::build_display_list_with_scroll(
            &self.dom,
            &self.font_db,
            self.caret_visible,
            self.scroll_offset(),
        ))
    }
}
