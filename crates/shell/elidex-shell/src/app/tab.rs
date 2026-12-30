//! Tab management for multi-tab browsing.
//!
//! Each tab owns a dedicated content thread, picture, and chrome state.

use std::thread::JoinHandle;
use std::time::Instant;

use elidex_net::broker::NetworkRoot;
use elidex_plugin::SecurityOrigin;
use elidex_render::Picture;

use super::unload_prompt::UnloadPrompt;
use crate::chrome::ChromeState;
use crate::ipc::{BrowserToContent, ContentToBrowser, LocalChannel, UnloadAnswer};

/// Unique identifier for a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TabId(pub(crate) u64);

/// Monotonic tab ID generator.
struct TabIdGenerator(u64);

impl TabIdGenerator {
    fn new() -> Self {
        Self(0)
    }

    fn next(&mut self) -> TabId {
        self.0 = self.0.checked_add(1).expect("TabId overflow");
        TabId(self.0)
    }
}

/// A single browser tab with its own content thread.
pub(super) struct Tab {
    pub(super) id: TabId,
    pub(super) channel: LocalChannel<BrowserToContent, ContentToBrowser>,
    pub(super) thread: JoinHandle<()>,
    /// False once every message of the thread was read and its end is gone.
    pub(super) connected: bool,
    /// When the user asked to close the tab, if so.
    pub(super) closing: Option<Instant>,
    /// The prompt that the page waits for, shown while the tab is active.
    pub(super) unload_prompt: Option<UnloadPrompt>,
    /// The network handles of the thread and of its workers.
    pub(super) network_root: NetworkRoot,
    pub(super) can_go_back: bool,
    pub(super) can_go_forward: bool,
    pub(super) chrome: ChromeState,
    /// The page's display list and those of its frames, as the thread sent them last.
    pub(super) picture: Picture,
    pub(super) window_title: String,
    /// The origin of the tab's document, as the tab reported it last; `None` for an error
    /// document, before the first report, and once the thread is gone. What is broadcast to
    /// an origin goes to the tabs that have it (HTML §12.2.1).
    pub(super) current_origin: Option<SecurityOrigin>,
}

impl Tab {
    /// Create a new tab.
    fn new(
        id: TabId,
        channel: LocalChannel<BrowserToContent, ContentToBrowser>,
        thread: JoinHandle<()>,
        chrome: ChromeState,
        window_title: String,
        network_root: NetworkRoot,
    ) -> Self {
        Self {
            id,
            channel,
            thread,
            connected: true,
            closing: None,
            unload_prompt: None,
            network_root,
            can_go_back: false,
            can_go_forward: false,
            chrome,
            picture: Picture::default(),
            window_title,
            current_origin: None,
        }
    }

    /// Shut down this tab's content thread.
    ///
    /// Sends `Shutdown`, refuses the navigation or the close that an open prompt is about,
    /// and blocks until the thread exits. Note: `thread.join()`
    /// may block indefinitely if the content thread is deadlocked. `std::thread`
    /// does not support timed joins; a timeout-based approach would require
    /// additional infrastructure (e.g. a shared `AtomicBool`).
    fn shutdown(mut self) {
        let _ = self.channel.send(BrowserToContent::Shutdown);
        self.answer_unload_prompt(UnloadAnswer::Stay, Instant::now());
        self.join();
    }

    /// Wait for the end of the thread. The channel goes first, and with it a prompt that was
    /// not read: the thread may wait for the answer.
    pub(super) fn join(self) {
        let Self {
            thread,
            channel,
            unload_prompt,
            ..
        } = self;
        drop((channel, unload_prompt));
        if let Err(e) = thread.join() {
            eprintln!("Content thread panicked: {e:?}");
        }
    }
}

/// Manages multiple tabs and tracks the active tab.
pub(super) struct TabManager {
    tabs: Vec<Tab>,
    active_id: Option<TabId>,
    id_gen: TabIdGenerator,
}

impl TabManager {
    /// Create an empty tab manager.
    pub(super) fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_id: None,
            id_gen: TabIdGenerator::new(),
        }
    }

    /// Create a new tab and return its ID. The new tab becomes active.
    /// `network_root` is that of the handle which `thread` got.
    pub(super) fn create_tab(
        &mut self,
        channel: LocalChannel<BrowserToContent, ContentToBrowser>,
        thread: JoinHandle<()>,
        chrome: ChromeState,
        title: String,
        network_root: NetworkRoot,
    ) -> TabId {
        let id = self.id_gen.next();
        self.tabs
            .push(Tab::new(id, channel, thread, chrome, title, network_root));
        // Its document is visible from the start.
        self.replace_active(id);
        id
    }

    /// Take the tab `id` out. If it was active, no tab is active now, and the
    /// second value is the tab that the caller makes active (prefer right, then
    /// left), if one is left.
    pub(super) fn remove(&mut self, id: TabId) -> Option<(Tab, Option<TabId>)> {
        let idx = self.tabs.iter().position(|t| t.id == id)?;
        let tab = self.tabs.remove(idx);
        if self.active_id != Some(id) {
            return Some((tab, None));
        }
        self.active_id = None;
        let successor = self.tabs.get(idx).or(self.tabs.last()).map(|t| t.id);
        Some((tab, successor))
    }

    /// Get the tab `id`.
    pub(super) fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// Get the active tab (immutable).
    pub(super) fn active_tab(&self) -> Option<&Tab> {
        let id = self.active_id?;
        self.tabs.iter().find(|t| t.id == id)
    }

    /// Get the active tab (mutable).
    pub(super) fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active_id?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// Make the tab `id` active. The tab that was active learns that it is hidden,
    /// and the new one that it is visible. Nothing happens if it is active already.
    pub(super) fn set_active(&mut self, id: TabId) {
        if self.active_id == Some(id) || !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        self.replace_active(id);
        if let Some(tab) = self.active_tab_mut() {
            tab.reset_unload_prompt();
            let _ = tab
                .channel
                .send(BrowserToContent::VisibilityChanged { visible: true });
        }
    }

    /// Make `id` the active tab and tell the one before it that it is hidden.
    fn replace_active(&mut self, id: TabId) {
        if let Some(old) = self.active_tab() {
            let _ = old
                .channel
                .send(BrowserToContent::VisibilityChanged { visible: false });
        }
        self.active_id = Some(id);
    }

    /// Get all tabs as a slice.
    pub(super) fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// Get all tabs mutably.
    pub(super) fn tabs_mut(&mut self) -> &mut [Tab] {
        &mut self.tabs
    }

    /// Number of open tabs.
    #[must_use]
    #[allow(dead_code)]
    pub(super) fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Get the active tab's ID.
    pub(super) fn active_id(&self) -> Option<TabId> {
        self.active_id
    }

    /// Get the tab ID after the active tab (wraps around).
    pub(super) fn next_tab_id(&self) -> Option<TabId> {
        let id = self.active_id?;
        let idx = self.tabs.iter().position(|t| t.id == id)?;
        let next_idx = (idx + 1) % self.tabs.len();
        Some(self.tabs[next_idx].id)
    }

    /// Get the tab ID before the active tab (wraps around).
    pub(super) fn prev_tab_id(&self) -> Option<TabId> {
        let id = self.active_id?;
        let idx = self.tabs.iter().position(|t| t.id == id)?;
        let prev_idx = if idx == 0 {
            self.tabs.len() - 1
        } else {
            idx - 1
        };
        Some(self.tabs[prev_idx].id)
    }

    /// Get the tab ID at position n (0-indexed). For Ctrl+1-9 shortcuts.
    pub(super) fn nth_tab_id(&self, n: usize) -> Option<TabId> {
        self.tabs.get(n).map(|t| t.id)
    }

    /// Shut down all tabs.
    pub(super) fn shutdown_all(&mut self) {
        // A join may wait on another tab's network activity.
        for tab in &self.tabs {
            tab.network_root.end();
        }
        for tab in self.tabs.drain(..) {
            tab.shutdown();
        }
        self.active_id = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc;

    fn create_test_tab(manager: &mut TabManager) -> TabId {
        let (browser_ch, content_ch) = ipc::channel_pair::<BrowserToContent, ContentToBrowser>();
        // Spawn a minimal thread that waits for its end.
        let thread = std::thread::spawn(move || {
            use std::time::Duration;
            loop {
                match content_ch.recv_timeout(Duration::from_secs(5)) {
                    Ok(BrowserToContent::Close | BrowserToContent::Shutdown) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        });
        manager.create_tab(
            browser_ch,
            thread,
            ChromeState::new(None),
            "Test".to_string(),
            elidex_net::broker::NetworkRoot::disconnected(),
        )
    }

    #[test]
    fn tab_id_monotonic() {
        let mut gen = TabIdGenerator::new();
        let a = gen.next();
        let b = gen.next();
        let c = gen.next();
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert_eq!(a.0, 1);
        assert_eq!(b.0, 2);
        assert_eq!(c.0, 3);
    }

    #[test]
    fn create_and_count() {
        let mut mgr = TabManager::new();
        assert_eq!(mgr.tab_count(), 0);
        assert!(mgr.active_tab().is_none());

        let id = create_test_tab(&mut mgr);
        assert_eq!(mgr.tab_count(), 1);
        assert_eq!(mgr.active_id(), Some(id));
    }

    #[test]
    fn switch_tab() {
        let mut mgr = TabManager::new();
        let id1 = create_test_tab(&mut mgr);
        let id2 = create_test_tab(&mut mgr);
        assert_eq!(mgr.active_id(), Some(id2));

        mgr.set_active(id1);
        assert_eq!(mgr.active_id(), Some(id1));

        // Invalid ID is ignored.
        mgr.set_active(TabId(9999));
        assert_eq!(mgr.active_id(), Some(id1));

        mgr.shutdown_all();
    }

    #[test]
    fn next_prev_tab() {
        let mut mgr = TabManager::new();
        let id1 = create_test_tab(&mut mgr);
        let id2 = create_test_tab(&mut mgr);
        let id3 = create_test_tab(&mut mgr);

        mgr.set_active(id1);
        assert_eq!(mgr.next_tab_id(), Some(id2));
        assert_eq!(mgr.prev_tab_id(), Some(id3)); // wraps

        mgr.set_active(id3);
        assert_eq!(mgr.next_tab_id(), Some(id1)); // wraps
        assert_eq!(mgr.prev_tab_id(), Some(id2));

        mgr.shutdown_all();
    }

    #[test]
    fn nth_tab() {
        let mut mgr = TabManager::new();
        let id1 = create_test_tab(&mut mgr);
        let id2 = create_test_tab(&mut mgr);

        assert_eq!(mgr.nth_tab_id(0), Some(id1));
        assert_eq!(mgr.nth_tab_id(1), Some(id2));
        assert_eq!(mgr.nth_tab_id(2), None);

        mgr.shutdown_all();
    }

    #[test]
    fn tabs_slice() {
        let mut mgr = TabManager::new();
        let _id1 = create_test_tab(&mut mgr);
        let _id2 = create_test_tab(&mut mgr);
        assert_eq!(mgr.tabs().len(), 2);

        mgr.shutdown_all();
    }

    #[test]
    fn active_tab_mut() {
        let mut mgr = TabManager::new();
        let _id = create_test_tab(&mut mgr);
        let tab = mgr.active_tab_mut().unwrap();
        tab.window_title = "Modified".to_string();
        assert_eq!(mgr.active_tab().unwrap().window_title, "Modified");

        mgr.shutdown_all();
    }

    #[test]
    fn shutdown_all() {
        let mut mgr = TabManager::new();
        create_test_tab(&mut mgr);
        create_test_tab(&mut mgr);
        create_test_tab(&mut mgr);
        assert_eq!(mgr.tab_count(), 3);

        mgr.shutdown_all();
        assert_eq!(mgr.tab_count(), 0);
        assert!(mgr.active_id().is_none());
    }
}
