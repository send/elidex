//! The scroll offset of a page's viewport. The committed one is the `ScrollState` of the
//! Document, and it changes only here, after a layout and before the list.

use elidex_ecs::{commit_scroll, WantedScroll};
use elidex_plugin::{Size, Vector};
use elidex_script_session::HostDriver;

use crate::content::scroll::scroll_offset_from_position;
use crate::PipelineResult;

impl PipelineResult {
    pub(crate) fn scroll_revision(&self) -> u64 {
        self.dom
            .world()
            .get::<&elidex_ecs::ScrollRevision>(self.document)
            .map_or(0, |v| v.0)
    }

    /// The committed scroll offset of the viewport.
    pub(crate) fn scroll_offset(&self) -> Vector {
        elidex_ecs::scroll_offset(&self.dom, self.document)
    }

    /// Ask for a scroll to `offset`, if any, at the next [`Self::settle_scroll`].
    pub(crate) fn want_scroll(&mut self, offset: Option<Vector>) {
        if let Some(wanted) = offset.map(WantedScroll) {
            let _ = self.dom.world_mut().insert_one(self.document, wanted);
        }
    }

    /// Commit the offset that is wanted, for the layout as it is now. Returns whether the
    /// committed offset changed. The request of a script wins over a [`WantedScroll`]. That is
    /// right for a new document, whose scripts run after the restore (HTML §7.4.6.2 steps 7.5.2
    /// and 9.4). A defect: a `popstate` listener wins too, though the restore follows the event
    /// (steps 7.4.3 and 7.4.4, `#11-popstate-scroll-overrides-restored-offset`).
    ///
    /// The VM keeps the request of a script, and a copy of the offset, because `scrollY` has
    /// to answer right after `scrollTo`, without a layout
    /// (`#11-forced-style-layout-flush-on-script-read`). The copy is written in any case: at
    /// the end of the page, a `scrollTo` past it leaves a wrong one.
    pub(crate) fn settle_scroll(&mut self) -> bool {
        let wanted = self.dom.world_mut().remove_one(self.document);
        let wanted = wanted.ok().map(|WantedScroll(offset)| offset);
        let script = self.runtime.take_pending_scroll();
        let moved = self.commit_page_scroll(script.map(scroll_offset_from_position).or(wanted));
        self.tell_script_the_offset();
        moved
    }

    /// Commit `wanted`, or else the offset that the viewport has, clamped to the content
    /// (CSSOM View §4, `scroll()` steps 7 and 8).
    /// Returns whether the committed offset changed. If not, the copy in the VM stays: it can
    /// hold a request of script that is not settled yet.
    pub(crate) fn commit_page_scroll(&mut self, wanted: Option<Vector>) -> bool {
        let extent = elidex_layout::screen_content_extent(&self.dom);
        let content = Size::new(
            extent.width.max(self.viewport.width),
            extent.height.max(self.viewport.height),
        );
        let moved = commit_scroll(&mut self.dom, self.document, content, self.viewport, wanted);
        if moved {
            self.tell_script_the_offset();
        }
        moved
    }

    fn tell_script_the_offset(&mut self) {
        let offset = self.scroll_offset();
        self.runtime
            .set_scroll_offset(offset.x.into(), offset.y.into());
    }
}

#[cfg(test)]
mod tests {
    use elidex_plugin::Vector;

    /// Only a change of the committed offset is told, but the copy in the VM is right after
    /// every commit.
    #[test]
    fn a_settling_tells_whether_the_offset_changed() {
        let html = "<body style='margin:0'><div style='height:868px'></div>";
        let mut p = crate::build_pipeline_interactive(html, "");
        for (script, wanted, moved, expected) in [
            ("", None, false, 0.),
            ("scrollTo(0, 99999)", None, true, 100.),
            ("scrollTo(0, 99999)", None, false, 100.),
            ("", Some(40.), true, 40.),
            ("", None, false, 40.),
            ("scrollTo(0, 60)", Some(80.), true, 60.),
            // The one that lost is gone.
            ("", None, false, 60.),
        ] {
            assert!(p.eval_script(script).outcome.is_ok());
            p.want_scroll(wanted.map(|y| Vector::new(0., y)));
            assert_eq!(p.settle_scroll(), moved, "{script} {wanted:?}");
            assert_eq!(p.scroll_offset(), Vector::new(0., expected));
            assert_eq!(p.runtime.eval_f64("scrollY"), f64::from(expected));
        }
    }
}
