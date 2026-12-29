//! The display list of a page: when it is current, and how it is made.

use std::sync::Arc;

use elidex_ecs::Entity;
use elidex_form::FormControlState;
use elidex_plugin::LayoutBox;
#[cfg(test)]
use elidex_render::DisplayList;

use crate::animation::{apply_active_animations, capture_before_change};
use crate::screen::{self, FrameDuties, Screen};
use crate::PipelineResult;

/// On a text control whose cursor input put somewhere: the next list has the control scrolled
/// to it ([`PipelineResult::scroll_to_cursors`]).
pub(super) struct ShowCursor;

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
        self.background_matches(false)
    }

    pub(super) fn background_settled(&self) -> bool {
        self.background_matches(true)
    }

    fn background_matches(&self, allow_selected_depth_limit: bool) -> bool {
        self.background_frame.as_ref().is_some_and(|frame| {
            !(frame.selected && elidex_layout::can_extend_layout(&self.dom, self.document))
                && frame.generated == self.dom.generated_revision()
                && self.dom.published_screen_generation().is_some_and(|g| {
                    frame.sites.sites(g).is_some()
                        || (allow_selected_depth_limit
                            && frame.selected
                            && frame.sites.depth_limited(g))
                })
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
        let Some(generation) = self.dom.published_screen_generation() else {
            return;
        };
        let Some((sites, checked)) = frame.sites.visited_sites(generation) else {
            return;
        };
        let complete = frame.sites.sites(generation).is_some();
        if frame.selected && (!complete || !self.dom.has_background_releases(self.document)) {
            return;
        }
        frame.selected = true;
        let slots = sites.iter().map(|site| (site.source, site.index));
        let changes = if complete {
            self.dom.reconcile_backgrounds(self.document, slots)
        } else {
            self.dom
                .reconcile_visited_backgrounds(self.document, slots, checked)
        };
        let repaint = changes.repaint;
        requests.update(changes);
        if repaint {
            // A changed layer can already have pixels, e.g. a shared parsed image.
            self.rebuild_screen_list();
        }
    }

    pub(super) fn rebuild_screen_list(&mut self) {
        self.scroll_to_cursors();
        let (list, sites) = elidex_render::build_screen_list(
            &self.dom,
            &self.font_db,
            self.caret_visible,
            self.scroll_offset,
        );
        self.display_list = Arc::new(list);
        if self.backgrounds.is_some() {
            // Keep the input snapshot even for an incomplete list, but
            // never pair that list with a previous walk's selection.
            if self
                .dom
                .published_screen_generation()
                .and_then(|g| sites.sites(g))
                .is_some()
                && self.background_current()
                && !elidex_layout::partial_layout(&self.dom, self.document)
            {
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

    /// Scroll each control with a [`ShowCursor`], if it is a text control with a single line,
    /// so that its cursor is inside it, and no further than the end of its text. This is the
    /// only writer of the scroll. It runs right before a list is built, so it reads the
    /// selection and the width that all listeners left. A control without a box keeps its
    /// scroll. The markers are gone afterwards.
    fn scroll_to_cursors(&mut self) {
        let world = self.dom.world();
        let marked: Vec<Entity> = world
            .query::<(Entity, &ShowCursor)>()
            .iter()
            .map(|(control, _)| control)
            .collect();
        for control in marked {
            let _ = self.dom.world_mut().remove_one::<ShowCursor>(control);
            let world = self.dom.world();
            let is_single_line = world
                .get::<&FormControlState>(control)
                .is_ok_and(|fcs| fcs.kind.is_single_line_text());
            if !is_single_line {
                continue;
            }
            let Ok(width) = world
                .get::<&LayoutBox>(control)
                .map(|layout| layout.content.size.width)
            else {
                continue;
            };
            let caret = elidex_render::text_field_caret(&self.dom, &self.font_db, control);
            let Some(caret) = caret else { continue };
            if let Ok(mut fcs) = self.dom.world_mut().get::<&mut FormControlState>(control) {
                fcs.scroll_offset_x = fcs
                    .scroll_offset_x
                    .max(caret.right - width)
                    .min(caret.left)
                    .clamp(0., (caret.line_right - width).max(0.));
            }
        }
    }

    /// Paint without publishing. The reuse check can replay this part alone.
    #[cfg(test)]
    pub(super) fn paint_screen_list(&self) -> Arc<DisplayList> {
        Arc::new(elidex_render::build_display_list_with_scroll(
            &self.dom,
            &self.font_db,
            self.caret_visible,
            self.scroll_offset,
        ))
    }
}
