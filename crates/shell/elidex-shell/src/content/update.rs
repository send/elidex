//! The rendering update of the page (HTML §8.1.7.3 "update the rendering").

use std::sync::Arc;

use elidex_script_session::HostDriver;

use super::{event_handlers, iframe, scroll, ContentState};

impl ContentState {
    /// Bring the page up to date and build its display list: script gets what is due
    /// before and after the paint, and the frames follow the tree.
    ///
    /// Canvas `ImageData` sync is deferred to this point (once per frame)
    /// instead of per-draw-call for efficiency.
    ///
    /// After re-render, delivers observer callbacks (`MutationObserver`,
    /// `ResizeObserver`, `IntersectionObserver`) per WHATWG spec ordering:
    /// mutations first, then resize, then intersection.
    ///
    /// Invalidates `focusable_cache` on any document-tree version change.
    pub(super) fn re_render(&mut self) {
        // First, because a prompt inside this render (a frame that the rescan below
        // navigates) owes the next one.
        self.render_owed = false;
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
        // Reconcile the focused-iframe side field against the parent's canonical
        // FOCUS bit — pass 1 of 2, the SYNCHRONOUS case, BEFORE the iframe render
        // pass below. A parent-side script `focus()` this turn may have moved the
        // FOCUS bit off the `<iframe>` element without `handle_click`'s blur path,
        // leaving a STILL-VISIBLE in-process child painting `:focus` / caret with
        // a stale `activeElement`. `current_focus` reads the canonical bit the
        // script already moved, so `reconcile_focused_iframe` blurs the child and
        // flags it `needs_render` here, before `re_render_all_iframes` rebuilds
        // the child display list — otherwise the visible iframe's blur lands a
        // frame late (Codex S2 R5). The complementary ASYNCHRONOUS case (the
        // iframe element made non-focusable by any mutation, VM-native included,
        // e.g. `iframe.hidden = true`) is reconciled only by the ungated step-17
        // focus fixup inside `crate::settle_before_paint` — see pass 2 below.
        event_handlers::reconcile_focused_iframe(self);

        // The update of a frame in this thread runs in the page's. Its new list is
        // recorded for the message that also carries the page's.
        iframe::re_render_all_iframes(self);

        crate::settle_before_paint(&mut self.pipeline);
        let clamped = self.paint();
        if pending_scroll.is_some() && !clamped {
            // The echo above had the content size from before this layout.
            self.echo_viewport_scroll();
        }

        // §4.3.8 version-delta — the ONE "did the DOM tree change this turn?"
        // signal replacing the boa flush-record stream. Snapshot AFTER
        // `crate::settle_before_paint` so any external-record flush mutations are folded in.
        // Every DOM-mutation class (childList / attribute / characterData) bumps
        // the document root's `inclusive_descendants_version` via `rev_version`'s
        // ancestor propagation; a detached-subtree mutation does NOT move the root
        // version, which is correct — rendering / in-document iframes / focusables
        // are document-tree facts.
        let current_dom_version = self
            .pipeline
            .dom
            .inclusive_descendants_version(self.pipeline.document);
        let dom_changed = current_dom_version != self.last_render_dom_version;
        self.last_render_dom_version = current_dom_version;

        // Invalidate the focusable cache on any document-tree change. The
        // §4.3.8 version-delta replaces the record-fed
        // `should_invalidate_focusable_cache`: under the VM flip the flush record
        // stream starves, so the coarser "tree changed at all" signal is used —
        // a superset of the old childList/focusability-attribute triggers (a
        // stale Tab order is never worse than an occasional harmless rebuild).
        if dom_changed {
            self.focusable_cache = None;
        }

        // Reconcile the focused-iframe side field — pass 2 of 2, the ASYNCHRONOUS
        // case, AFTER the step-17 focus fixup of `crate::settle_before_paint`. When a parent
        // mutation makes the focused `<iframe>` non-focusable (e.g.
        // `iframe.hidden = true`), the fixup (WHATWG HTML "update the rendering"
        // step 17) runs INSIDE `crate::settle_before_paint` above — after pass 1 ran with the
        // bit still set — and moves the parent's focus to the viewport through the
        // canonical transition, which also fired `blur` at the `<iframe>` element.
        // By now the bit is cleared, so `current_focus` no longer points at the
        // `<iframe>` and this pass blurs the child, clearing
        // its JS-observable `activeElement` and dropping `focused_iframe` so key
        // routing stops. A non-focusable iframe is not composited, so its display
        // list staleness is moot — `blur_iframe_focus` flags `needs_render`, which the
        // next turn consumes (`any_iframe_needs_render`; Codex S2 R8). (The parent / in-process / OOP step-17
        // fixup itself shares the one `crate::settle_before_paint` chokepoint — see there.)
        event_handlers::reconcile_focused_iframe(self);

        // `MutationObserver` + CE delivery for the flushed records is now internal
        // to `crate::settle_before_paint` (via `deliver_records_and_drain`); re-delivering
        // here would DOUBLE-FIRE observers, so this stage no longer delivers the
        // records after layout — only the layout-derived observers below.

        // Deliver the queued ResizeObserver + IntersectionObserver callbacks
        // (spec order: resize before intersection) after layout is complete. The
        // VM reads the viewport from bound state, so no `Rect` is passed.
        self.pipeline.deliver_layout_observations();

        // Detect iframe additions/removals/re-navigations via the §4.3.8
        // version-delta: when the document tree changed this turn, a full-document
        // diff-scan reconciles the registry (the record-fed `detect_iframe_mutations`
        // starved under the VM flush). Gated on `dom_changed` so the full walk runs
        // only when something actually moved.
        let iframes_changed = if dom_changed {
            iframe::rescan_iframes_by_diff(self)
        } else {
            false
        };

        // Check lazy iframes: load those that have entered the viewport.
        let lazy_loaded = iframe::check_lazy_iframes(self);

        // A second list, of what script changed after the first one was built: the
        // observer callbacks above, and a frame's `load` listener that ran in the rescan.
        // The message that has a frame's end must show the page as that script left it.
        // `docs/plans/2026-12-frame-display-lists.md` §6.2 removes this build.
        if iframes_changed || lazy_loaded {
            self.pipeline.rebuild_screen_list();
        }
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
