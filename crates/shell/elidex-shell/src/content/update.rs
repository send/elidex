//! The rendering updates of the page and of the frames in its thread (HTML §8.1.7.3
//! "update the rendering").

use std::sync::Arc;

use elidex_script_session::HostDriver;

use super::{event_handlers, iframe, scroll, ContentState};

impl ContentState {
    /// Update the documents of this thread that need it: the page, then its frames in tree
    /// order (HTML §8.1.7.3 "update the rendering" step 2). Returns whether one was updated.
    /// It sends nothing. The caller does ([`Self::send_picture`]), when its other work for
    /// the message is done.
    pub(super) fn update_documents(&mut self) -> bool {
        let page = self.pipeline.needs_update();
        if page {
            self.re_render();
        } else {
            // A click in a frame can end with the focus of the page where it was, because a
            // `blur` listener took it back. The page has nothing to update then, but the
            // frame has to lose the focus that the click gave it.
            event_handlers::reconcile_focused_iframe(self);
            if self.wheel_scrolled {
                self.after_list(false);
            }
        }
        iframe::render_frames(self) | page
    }

    /// The page changed in a way that its version does not show.
    pub(super) fn page_changed(&mut self) {
        self.pipeline.update_due = true;
        self.update_documents();
    }

    /// The update of the page: script gets what is due before the paint, the list is built,
    /// and [`Self::after_list`] follows. [`Self::update_documents`] is the only caller.
    ///
    /// Canvas `ImageData` sync is deferred to this point (once per frame)
    /// instead of per-draw-call for efficiency.
    ///
    /// Observer callbacks run in this order: `MutationObserver` before the paint, then
    /// `ResizeObserver` and `IntersectionObserver` after the list.
    fn re_render(&mut self) {
        self.pipeline.sync_dirty_canvases();

        // Drain any pending JS scroll (scrollTo/scrollBy) and apply the requested
        // offset so the display list builds toward it. The CLAMP is deferred to
        // AFTER [`Self::paint`] recomputes layout: a script that
        // mutated layout and scrolled in the same turn — e.g. appended tall
        // content then `scrollTo` its bottom — must clamp against the NEW content
        // size, not the stale pre-layout one (Codex R6 "clamp script scrolls
        // after layout is refreshed").
        let pending_scroll = self.pipeline.runtime.take_pending_scroll();
        if let Some((x, y)) = pending_scroll {
            // f64 (DOM coordinates) → f32 (render-space `Vector`) at the seam.
            #[allow(clippy::cast_possible_truncation)]
            // render coords are f32; the f64→f32 narrowing is intentional
            let offset = elidex_plugin::Vector::new(x as f32, y as f32);
            self.viewport_scroll.scroll_offset = offset;
        }

        // Echo to the JS-observable consumers (scrollX/scrollY + the document-root
        // ScrollState for getBoundingClientRect) through the shared chokepoint.
        self.echo_viewport_scroll();
        crate::settle_before_paint(&mut self.pipeline);
        let clamped = self.paint();
        // The version of this list. The style pass of the paint gives a new one, and script
        // that runs from here on gives another, which is a reason for the next update.
        let version = self.pipeline.tree_version();
        let tree_changed = self.pipeline.listed_version.replace(version) != Some(version);
        if pending_scroll.is_some() && !clamped {
            // The echo above had the content size from before this layout.
            self.echo_viewport_scroll();
        }

        // Every DOM-mutation class (childList / attribute / characterData) moves the
        // version of the document root. A mutation of a detached subtree does not, which is
        // correct: rendering, connected iframes and focusable elements are document-tree
        // facts. A stale Tab order is worse than a harmless rebuild, so any change drops
        // the cache.
        if tree_changed {
            self.focusable_cache = None;
        }

        // Script can have moved the focus of the page off the `<iframe>` element, and the
        // focus fixup of the settling (HTML §8.1.7.3 "update the rendering" step 17) moves
        // it if the element is no longer focusable. The frame then loses its focus here,
        // before it is updated, so its list in the same message is without it.
        event_handlers::reconcile_focused_iframe(self);

        self.after_list(tree_changed);
    }

    /// What follows a new list or a scroll by the wheel: the layout observers of the page
    /// (HTML §8.1.7.3 "update the rendering" steps 16 and 19), the frames that the tree
    /// gained, lost or navigated, and the lazy frames that came near the viewport.
    ///
    /// `tree_changed`: the tree is not the one of the update before, so the frames have to
    /// be compared with it.
    fn after_list(&mut self, tree_changed: bool) {
        self.wheel_scrolled = false;
        self.pipeline.deliver_layout_observations();
        if tree_changed {
            iframe::rescan_iframes_by_diff(self);
        }
        iframe::check_lazy_iframes(self);
        self.settle_backgrounds();
    }

    /// Choose the background images of the list. What script changed after the list was
    /// built waits for the next update. For a resize observer that is a defect against HTML
    /// §8.1.7.3 "update the rendering" step 16.2, which lays out again after the callbacks
    /// of the same update (`#11-resize-observer-no-loop-back`). Script that only read the layout can have published
    /// boxes that the list does not have; the list is then built again, without an update,
    /// because a layout observer that reads in each call would have no last one.
    fn settle_backgrounds(&mut self) {
        if self.pipeline.backgrounds.is_none() {
            return;
        }
        if self.pipeline.background_inputs_changed() {
            self.pipeline.update_due = true;
        } else if !self.pipeline.background_current() {
            self.pipeline.rebuild_screen_list();
        }
        self.pipeline.select_backgrounds();
    }

    /// Lay out the page as script left it, build the list again and choose its background
    /// images, for a caller outside an update that needs the new boxes at once. Returns
    /// whether the list was not current.
    pub(super) fn refresh_backgrounds(&mut self) -> bool {
        if self.pipeline.backgrounds.is_none() || self.pipeline.background_current() {
            return false;
        }
        self.pipeline.update_due |= self.pipeline.background_inputs_changed();
        self.pipeline.refresh_background_layout();
        scroll::update_viewport_scroll_dimensions(self);
        self.pipeline.scroll_offset = self.viewport_scroll.scroll_offset;
        self.echo_viewport_scroll();
        self.pipeline.rebuild_screen_list();
        self.pipeline.select_backgrounds();
        true
    }

    /// Style, layout and display list of the page as it is now, with this thread's scroll
    /// offset and caret. It runs no script and waits for no frame thread. Returns whether the
    /// offset was clamped; then it has been echoed.
    pub(super) fn paint(&mut self) -> bool {
        self.pipeline.caret_visible = self.caret_visible;
        let offset = self.viewport_scroll.scroll_offset;
        self.pipeline.scroll_offset = offset;
        crate::paint(&mut self.pipeline);

        // Clamp to the new layout: a script that added content and scrolled to its end
        // means the new end, and content that shrank can leave the offset past it. The
        // clamp only shrinks the offset, so the list has a `PushScrollOffset` to patch.
        scroll::update_viewport_scroll_dimensions(self);
        let clamped = self.viewport_scroll.scroll_offset;
        if clamped == offset {
            return false;
        }
        self.pipeline.scroll_offset = clamped;
        Arc::make_mut(&mut self.pipeline.display_list).update_scroll_offset(clamped);
        self.echo_viewport_scroll();
        true
    }
}
