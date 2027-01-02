//! The rendering updates of the page and of the frames in its thread (HTML §8.1.7.3
//! "update the rendering").

use elidex_script_session::HostDriver;

use super::{event_handlers, iframe, ContentState};

impl ContentState {
    /// Update the documents of this thread that need it: the page, then its frames in tree
    /// order (HTML §8.1.7.3 "update the rendering" step 2). It sends no
    /// picture. The caller does ([`Self::send_picture`]), when its other work for the message
    /// is done.
    ///
    /// If this update is a rendering opportunity, the animations of all documents take its
    /// time and send their events first (step 11), so that style and paint see that time
    /// and what the listeners changed. A frame that a listener named is navigated before a
    /// layout observer can remove it.
    pub(super) fn update_documents(&mut self) {
        if let Some(now) = self.take_frame_opportunity() {
            iframe::run_document_frames(self, now);
            self.hand_on_requests();
        }
        self.paint_documents();
    }

    /// The update without the question whether it is a rendering opportunity.
    pub(super) fn paint_documents(&mut self) {
        if self.pipeline.needs_update() {
            self.re_render();
        } else if self.viewport_scrolled {
            self.after_list(false);
        }
        // The focus of the page can have left the `<iframe>` element: by a script, by the
        // focus fixup of the settling (HTML §8.1.7.3 "update the rendering" step 17) or by a
        // layout observer. Also without an update: a `blur` listener of the page can take
        // back the focus that a click in a frame moved. The frame loses its focus here,
        // before its update, so its list in the same message is without it.
        event_handlers::reconcile_focused_iframe(self);
        iframe::render_frames(self);
    }

    /// The page changed in a way that its version does not show.
    pub(super) fn page_changed(&mut self) {
        self.pipeline.update_due = true;
        self.update_documents();
    }

    /// The update of the page: script gets what is due before the paint, the list is built,
    /// and [`Self::after_list`] follows. [`Self::paint_documents`] is the only caller.
    ///
    /// Canvas `ImageData` sync is deferred to this point (once per frame)
    /// instead of per-draw-call for efficiency.
    ///
    /// Observer callbacks run in this order: `MutationObserver` before the paint, then
    /// `ResizeObserver` and `IntersectionObserver` after the list.
    fn re_render(&mut self) {
        #[cfg(test)]
        super::event_order_tests::before_paint(&self.pipeline);
        self.pipeline.sync_dirty_canvases();

        crate::settle_before_paint(&mut self.pipeline);
        self.paint();
        // The version of this list. The style pass of the paint gives a new one, and script
        // that runs from here on gives another, which is a reason for the next update.
        let version = self.pipeline.tree_version();
        let tree_changed = self.pipeline.listed_version.replace(version) != Some(version);

        // Every DOM-mutation class (childList / attribute / characterData) moves the
        // version of the document root. A mutation of a detached subtree does not, which is
        // correct: rendering, connected iframes and focusable elements are document-tree
        // facts. A stale Tab order is worse than a harmless rebuild, so any change drops
        // the cache.
        if tree_changed {
            self.focusable_cache = None;
        }

        self.after_list(tree_changed);
    }

    /// What follows a new list or a scroll by the user: the layout observers of the page
    /// (HTML §8.1.7.3 "update the rendering" steps 16 and 19), the frames that the tree
    /// gained, lost or navigated, and the lazy frames that came near the viewport.
    ///
    /// `tree_changed`: the tree is not the one of the update before, so the frames have to
    /// be compared with it.
    fn after_list(&mut self, tree_changed: bool) {
        self.viewport_scrolled = false;
        self.pipeline.deliver_layout_observations();
        if tree_changed {
            iframe::rescan_iframes_by_diff(self);
        }
        iframe::check_lazy_iframes(self);
        self.pipeline.settle_backgrounds();
    }

    /// Lay out the page as script left it, build the list again and choose its background
    /// images, for a caller outside an update that needs the new boxes at once. Returns
    /// whether this call rebuilt the list.
    pub(super) fn refresh_backgrounds(&mut self) -> bool {
        if self.pipeline.backgrounds.is_none() {
            return false;
        }
        let Some(entry) = self.pipeline.background_update_entry() else {
            return false;
        };
        // The scroll that is taken here is still a reason for an update: the layout observers
        // and the lazy frames have to see it.
        self.pipeline.update_due |=
            self.pipeline.background_inputs_changed() || self.pipeline.runtime.has_pending_scroll();
        self.pipeline.refresh_layout(entry);
        self.pipeline.settle_scroll();
        self.pipeline.rebuild_screen_list();
        self.pipeline.select_backgrounds();
        true
    }

    /// Style, layout, scroll offset and display list of the page as it is now, with this
    /// thread's caret. It runs no script and waits for no frame thread.
    pub(super) fn paint(&mut self) {
        self.pipeline.caret_visible = self.caret_visible;
        crate::paint(&mut self.pipeline);
    }
}

impl crate::PipelineResult {
    /// Choose the background images of the list. What script changed after the list was
    /// built waits for the next update. For a resize observer that is a defect against HTML
    /// §8.1.7.3 "update the rendering" step 16.2, which lays out again after the callbacks
    /// of the same update (`#11-resize-observer-no-loop-back`). Script that only read the
    /// layout can have published boxes that the list does not have; the list is then built
    /// again, without an update, because a layout observer that reads in each call would
    /// have no last one.
    pub(super) fn settle_backgrounds(&mut self) {
        if self.backgrounds.is_none() {
            return;
        }
        if self.background_inputs_changed() {
            self.update_due = true;
        } else if !self.background_settled() {
            self.rebuild_screen_list();
        }
        self.select_backgrounds();
    }
}
