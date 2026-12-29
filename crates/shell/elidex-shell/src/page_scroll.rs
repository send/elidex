//! The scroll offset of a page's viewport. The committed one is the `ScrollState` of the
//! Document, and it changes only here, after a layout and before the list.

use elidex_ecs::{commit_scroll, WantedScroll};
use elidex_plugin::{Size, Vector};
use elidex_script_session::HostDriver;

use crate::content::scroll::scroll_offset_from_position;
use crate::PipelineResult;

impl PipelineResult {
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
    /// committed offset changed. The request of a script wins over a [`WantedScroll`].
    ///
    /// The VM keeps the request of a script, and a copy of the offset, because `scrollY` has
    /// to answer right after `scrollTo`, without a layout
    /// (`#11-forced-style-layout-flush-on-script-read`).
    pub(crate) fn settle_scroll(&mut self) -> bool {
        let wanted = self.dom.world_mut().remove_one(self.document);
        let wanted = wanted.ok().map(|WantedScroll(offset)| offset);
        let script = self.runtime.take_pending_scroll();
        self.commit_page_scroll(script.map(scroll_offset_from_position).or(wanted))
    }

    /// Commit `wanted`, or else the offset that the viewport has, clamped to the content.
    /// Returns whether the committed offset changed. The copy in the VM is written in any
    /// case: at the end of the page, a `scrollTo` past it leaves a wrong one.
    pub(crate) fn commit_page_scroll(&mut self, wanted: Option<Vector>) -> bool {
        let extent = elidex_layout::screen_content_extent(&self.dom);
        let content = Size::new(
            extent.width.max(self.viewport.width),
            extent.height.max(self.viewport.height),
        );
        let moved = commit_scroll(&mut self.dom, self.document, content, self.viewport, wanted);
        let offset = self.scroll_offset();
        self.runtime
            .set_scroll_offset(offset.x.into(), offset.y.into());
        moved
    }
}
