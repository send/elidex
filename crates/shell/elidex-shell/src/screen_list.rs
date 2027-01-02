//! The display list of a page: when it is current, and how it is made.

use std::sync::Arc;

use elidex_ecs::Entity;
use elidex_form::FormControlState;
use elidex_layout::LayoutEntry;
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
    selector_state: u64,
    pub(super) selected_generation: Option<u64>,
    authored: u64,
    generated: u64,
    base: Option<url::Url>,
}

impl PipelineResult {
    pub(super) fn background_inputs_changed(&self) -> bool {
        self.background_frame.as_ref().is_some_and(|frame| {
            frame.authored != self.dom.authored_revision()
                || frame.selector_state != self.dom.selector_state_version(self.document)
                || !frame.states.matches(&self.dom)
                || frame
                    .base
                    .as_ref()
                    .is_some_and(|base| !screen::same_base(base, &self.api_base_url()))
        })
    }

    fn same_background_generation(&self, frame: &BackgroundFrame) -> bool {
        self.dom
            .published_screen_generation()
            .is_some_and(|g| frame.sites.sites(g).is_some())
    }

    pub(super) fn background_current(&self) -> bool {
        self.background_matches(false)
    }

    pub(super) fn background_settled(&self) -> bool {
        self.background_matches(true)
    }

    fn background_matches(&self, allow_selected_depth_limit: bool) -> bool {
        self.background_frame.as_ref().is_some_and(|frame| {
            frame.generated == self.dom.generated_revision()
                && self.dom.published_screen_generation().is_some_and(|g| {
                    frame.sites.sites(g).is_some()
                        || (allow_selected_depth_limit
                            && frame.selected_generation == Some(g)
                            && frame.sites.depth_limited(g))
                })
                && !self.background_inputs_changed()
        })
    }

    // Initial selection uses the list as published. Only a subsequent update
    // may extend it, regardless of whether its images have been selected.
    pub(super) fn background_update_entry(&self) -> Option<LayoutEntry> {
        if !self.background_settled() {
            return Some(LayoutEntry::capture());
        }
        if !elidex_layout::partial_layout(&self.dom) {
            return None;
        }
        let entry = LayoutEntry::capture();
        entry.can_extend(&self.dom).then_some(entry)
    }

    // Like a geometry read: no transition starts, observers or new clock sample.
    pub(super) fn refresh_layout(&mut self, entry: LayoutEntry) {
        let screen = Screen::from(&*self);
        if let Some(overflow) = screen.open_overflow(&self.dom, entry) {
            self.viewport_overflow = overflow;
        } else {
            capture_before_change(&mut self.dom, self.document);
            let pass = screen.begin(
                &mut self.dom,
                &mut self.animation_engine,
                FrameDuties::Open,
                entry,
            );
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
        if frame.selected_generation == Some(generation)
            && (!complete || !self.dom.has_background_releases(self.document))
        {
            return;
        }
        frame.selected_generation = Some(generation);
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
        elidex_plugin::tally::stage("list begin");
        let (list, sites) = elidex_render::build_screen_list(
            &self.dom,
            &self.font_db,
            self.caret_visible,
            self.scroll_offset(),
        );
        elidex_plugin::tally::stage("list end");
        elidex_plugin::tally::shaper_sums();
        elidex_plugin::tally::high_lines();
        self.display_list = Arc::new(list);
        self.listed_scroll = self.scroll_revision();
        if self.backgrounds.is_some() {
            // A partial walk cannot reuse a previous selection, even
            // when both lists came from the same layout generation.
            let complete = self
                .dom
                .published_screen_generation()
                .is_some_and(|g| sites.sites(g).is_some());
            if complete && self.background_current() {
                return;
            }
            // A pass can refresh the input snapshot while keeping the same boxes.
            let (sites, selected_generation) = match self.background_frame.take() {
                Some(frame) if complete && self.same_background_generation(&frame) => {
                    (frame.sites, frame.selected_generation)
                }
                _ => (sites, None),
            };
            self.background_frame = Some(Box::new(BackgroundFrame {
                states: screen::Snapshot::read(&self.dom, |state| *state),
                selector_state: self.dom.selector_state_version(self.document),
                selected_generation,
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
            self.scroll_offset(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_stack::test_seam::with_rendering_space;

    fn sources(page: &PipelineResult) -> Vec<Entity> {
        let generation = page.dom.published_screen_generation().unwrap();
        page.background_frame
            .as_ref()
            .unwrap()
            .sites
            .sites(generation)
            .unwrap()
            .iter()
            .map(|site| site.source)
            .collect()
    }

    #[test]
    fn partial_layout_selects_the_new_shallow_background_before_recovery() {
        let _off = screen::check::check_off();
        let mut page = crate::build_pipeline_interactive(
            "<div id=old></div><div id=new></div><section><section><div id=deep></div></section></section>",
            "div{height:20px} #old,#deep{background-image:url(data:,old)}",
        );
        page.backgrounds = Some(Box::default());
        crate::paint(&mut page);
        let id = |name| page.dom.find_by_id(page.document, name).unwrap();
        let (old, new, deep) = (id("old"), id("new"), id("deep"));
        assert_eq!(sources(&page), [old, deep]);
        page.select_backgrounds();
        let change = page.eval_script(
            "document.getElementById('old').style.backgroundImage='none';
             document.getElementById('new').style.backgroundImage='url(data:,new)'",
        );
        assert!(change.error.is_none());
        // Force a fresh layout at each cut, until the shallow sibling is placed.
        for skip in 1..64 {
            let entry = with_rendering_space(0, 0, LayoutEntry::capture);
            let edit = page.eval_script(&format!(
                "document.getElementById('new').style.width='{skip}px'"
            ));
            assert!(edit.error.is_none());
            with_rendering_space(skip, 0, || {
                let screen = Screen::from(&page);
                let _ = crate::style_and_layout(&mut page, &screen, entry);
            });
            page.rebuild_screen_list();
            if sources(&page) != [new] {
                continue;
            }
            assert!(elidex_layout::partial_layout(&page.dom));
            let generation = page.dom.published_screen_generation().unwrap();
            let selected =
                |page: &PipelineResult| page.background_frame.as_ref().unwrap().selected_generation;
            let check_update = |page: &PipelineResult| {
                assert!(with_rendering_space(0, 0, || page.background_update_entry()).is_none());
                assert!(page.background_update_entry().is_some());
            };
            assert_eq!(selected(&page), None);
            check_update(&page);
            page.select_backgrounds();
            assert_eq!(selected(&page), Some(generation));
            check_update(&page);
            page.rebuild_screen_list();
            assert_eq!(selected(&page), Some(generation));
            check_update(&page);
            assert_eq!(sources(&page), [new]);
            crate::paint(&mut page);
            assert!(!elidex_layout::partial_layout(&page.dom));
            assert_eq!(sources(&page), [new, deep]);
            return;
        }
        panic!("no cut between the shallow and deep backgrounds");
    }
}
