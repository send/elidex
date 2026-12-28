//! The life of a close: the request, the removal of the tab, its successor, and
//! the end of the application when no tab is left.
//!
//! The browser thread never waits for the script of a page. It asks the tab's
//! thread to end and goes on; [`App::remove_ended`] takes the tab away when the
//! thread has ended.

use std::time::{Duration, Instant};

use super::tab::{Tab, TabId, TabManager};
use super::App;
use crate::ipc::{BrowserToContent, UnloadAnswer};

/// How long a closing tab keeps the time to end by itself. After it, a further
/// close by the user removes the tab without its thread.
pub(super) const CLOSE_GRACE: Duration = Duration::from_secs(5);

impl App {
    /// The user closes the tab `id` at `now`.
    ///
    /// The first request asks the thread to end, and the tab stays until it has.
    /// A repeated one does nothing during [`CLOSE_GRACE`]: a double click must not
    /// take the page's time to unload. After that it leaves the thread behind.
    ///
    /// While the prompt of the close is open, the user decides and no time runs: a further
    /// request shows the prompt. The open prompt of a navigation is refused.
    pub(super) fn request_close(&mut self, id: TabId, now: Instant) {
        let Some(tab) = self.tab_manager.as_mut().and_then(|mgr| mgr.tab_mut(id)) else {
            return;
        };
        if !tab.connected {
            self.join_and_remove(id);
            return;
        }
        if tab.asks_about_close() {
            self.activate_tab(id);
            return;
        }
        match tab.closing {
            None => {
                let _ = tab.channel.send(BrowserToContent::Close);
                tab.closing = Some(now);
                tab.answer_unload_prompt(UnloadAnswer::Stay, now);
            }
            Some(since) if now.saturating_duration_since(since) >= CLOSE_GRACE => {
                self.leave_behind(id);
            }
            Some(_) => {}
        }
    }

    /// The user closes the window at `now`: [`Self::request_close`] for every tab. Of those
    /// whose prompt of a close is open already, one is shown.
    /// The window stays until no tab is left ([`Self::is_finished`]).
    pub(super) fn close_window(&mut self, now: Instant) {
        let ids: Vec<TabId> = self
            .tab_manager
            .iter()
            .flat_map(TabManager::tabs)
            .filter(|tab| !tab.asks_about_close())
            .map(|tab| tab.id)
            .collect();
        for id in ids {
            self.request_close(id, now);
        }
        self.show_next_close_prompt();
        if let Some(state) = &self.render_state {
            state.window.request_redraw();
        }
    }

    /// Remove every closing tab whose thread has ended. Return whether there was
    /// one. A tab whose thread ended without a close stays, with its last frame.
    ///
    /// The caller has read all messages of such a tab: `connected` is false only
    /// after the last one.
    pub(super) fn remove_ended(&mut self) -> bool {
        let ended: Vec<TabId> = self
            .tab_manager
            .iter()
            .flat_map(TabManager::tabs)
            .filter(|tab| tab.closing.is_some() && !tab.connected)
            .map(|tab| tab.id)
            .collect();
        for &id in &ended {
            self.join_and_remove(id);
        }
        !ended.is_empty()
    }

    /// Whether the application has nothing left to show: the first tab was made,
    /// and no tab is left. Never true in app mode, which has no tabs.
    pub(super) fn is_finished(&self) -> bool {
        self.viewport.pending_initial_spawn.is_none()
            && self
                .tab_manager
                .as_ref()
                .is_some_and(|mgr| mgr.tabs().is_empty())
    }

    /// Make the tab `id` active. The tab that was active learns that it is hidden,
    /// and the new one that it is visible. Nothing happens if it is active already.
    pub(super) fn activate_tab(&mut self, id: TabId) {
        let Some(mgr) = &mut self.tab_manager else {
            return;
        };
        if mgr.active_id() == Some(id) {
            return;
        }
        if let Some(old_tab) = mgr.active_tab() {
            let _ = old_tab
                .channel
                .send(BrowserToContent::VisibilityChanged { visible: false });
        }
        mgr.set_active(id);
        if let Some(new_tab) = mgr.active_tab_mut() {
            new_tab.reset_unload_prompt();
            let _ = new_tab
                .channel
                .send(BrowserToContent::VisibilityChanged { visible: true });
        }
    }

    /// Remove a tab whose thread has dropped its channel. The join waits only for
    /// the rest of the thread's locals.
    fn join_and_remove(&mut self, id: TabId) {
        if let Some(tab) = self.remove_tab(id) {
            tab.join();
        }
    }

    /// Remove a tab whose thread may never end. The thread goes on without its
    /// tab and its network. It cannot be trusted to write `localStorage` to the
    /// disk, and the application may end next, so that happens here.
    fn leave_behind(&mut self, id: TabId) {
        let Some(_tab) = self.remove_tab(id) else {
            return;
        };
        self.origin_storage.web_storage().flush_dirty();
    }

    /// Take the tab `id` out. If it was active, its neighbour becomes active.
    fn remove_tab(&mut self, id: TabId) -> Option<Tab> {
        let (tab, successor) = self.tab_manager.as_mut()?.remove(id)?;
        if let Some(process) = &self.network_process {
            process.end_family(tab.network_family.clone());
        }
        if let Some(successor) = successor {
            self.activate_tab(successor);
        }
        Some(tab)
    }
}
