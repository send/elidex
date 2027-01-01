//! Iframe context management for multi-document support (WHATWG HTML §4.8.5).
//!
//! Manages same-origin (in-process) and cross-origin (out-of-process) iframes
//! within a content thread.
//!
//! ## Module structure
//!
//! - `types` — IPC messages, handle types, metadata, load context
//! - `load` — URL resolution, security checks, pipeline construction
//! - `referrer` — W3C Referrer Policy computation for child documents
//! - `thread` — Cross-origin iframe thread event loop
//! - `lifecycle` — Mutation detection, lazy loading, unloading, DOM scanning
//! - `render` — Rendering updates and animation frames of the frames
//! - `turn` — One turn of a frame's document

#[cfg(not(test))]
use elidex_plugin::try_spawn_script_thread as spawn_frame;
#[cfg(test)]
use frame_network_tests::spawn_frame;

mod lifecycle;
mod load;
mod messages;
mod referrer;
mod render;
pub(super) mod thread;
mod turn;
mod types;

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;

use crossbeam_channel::Sender;
use elidex_ecs::{EcsDom, Entity, NavigableId};
use elidex_render::{DisplayList, FrameChange};
use elidex_script_session::{HostDriver, WindowRoutes};

pub(super) use lifecycle::{
    ask_documents_to_unload, check_lazy_iframes, deliver_frame_tasks, find_iframe_by_name,
    navigate_iframe, rescan_iframes_by_diff, scan_initial_iframes, unload_frames, FramesAsked,
};
// Exposed within `content` for the OOP-path ordering tests
// (`content_iframe_security_tests`), which drive the OOP entry directly with a
// synthesized `LoadedDocument`.
#[cfg(test)]
pub(super) use frame_network_tests::make_out_of_process_entry;
pub(super) use render::{
    any_iframe_needs_animation_frame, any_iframe_needs_update, next_iframe_timer_deadline,
    render_frames, run_document_frames,
};
pub(super) use thread::{click_event_types, mouse_event_init_from_click};
#[cfg(test)]
pub(super) use thread::{
    dispatch_click_in_pipeline, dispatch_key_in_pipeline, FrameThread, FRAME_ANSWER_LIMIT,
};
pub(super) use turn::run_frame_turns;
#[cfg(test)]
pub(super) use turn::{run_frame_tasks, run_frame_turn};
pub use types::*;

use lifecycle::destroy_iframe_handle;

// ---------------------------------------------------------------------------
// IframeRegistry
// ---------------------------------------------------------------------------

#[cfg(test)]
thread_local! {
    /// One recorder for the initial blank document and the following navigation.
    pub(super) static CREDENTIALLESS_NETWORK: std::cell::RefCell<Option<std::rc::Rc<elidex_net::broker::NetworkHandle>>> =
        const { std::cell::RefCell::new(None) };

    /// Runs after each message that [`IframeRegistry::drain_frames`] read.
    pub(super) static AFTER_READ: std::cell::RefCell<Option<Box<dyn FnMut()>>> =
        const { std::cell::RefCell::new(None) };
}

/// Registry of all iframes owned by a content thread.
///
/// Keyed by the `<iframe>` element entity in the parent DOM.
/// Also tracks lazy-loading pending entities.
#[derive(Default)]
pub struct IframeRegistry {
    entries: HashMap<Entity, IframeEntry>,
    pub(in crate::content) inbox: messages::WindowInbox,
    /// Entities awaiting lazy load (`loading="lazy"` iframes not yet in viewport).
    lazy_pending: Vec<(Entity, NavigableId)>,
    /// Frame documents that finished loading, oldest first.
    /// `deliver_frame_tasks` takes them, and skips one that its element no
    /// longer shows.
    finished_documents: Vec<(Entity, crate::DocumentGeneration)>,
    /// What changed in what the frames show since [`Self::take_changes`], oldest first.
    /// Each way out of `entries` records [`FrameChange::Ended`] here.
    changes: Vec<(NavigableId, FrameChange)>,
}

impl IframeRegistry {
    /// Create an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub(in crate::content) fn insert(
        &mut self,
        entity: Entity,
        entry: IframeEntry,
        visible: bool,
        parent: &mut crate::PipelineResult,
    ) -> bool {
        let routes = self.inbox.register(entity, parent);
        self.activate(entity, entry, visible, routes, &mut parent.dom)
    }

    fn activate(
        &mut self,
        entity: Entity,
        entry: IframeEntry,
        visible: bool,
        routes: WindowRoutes,
        dom: &mut EcsDom,
    ) -> bool {
        drop(self.remove(entity, dom));
        dom.register_iframe_document(entity);
        let entry = self.entries.entry(entity).insert_entry(entry).into_mut();
        match &mut entry.handle {
            IframeHandle::OutOfProcess(oop) => {
                if oop
                    .channel
                    .send(BrowserToIframe::Activate { visible, routes })
                    .is_err()
                {
                    let failed = self.remove(entity, dom).expect("registered frame");
                    destroy_iframe_handle(failed.handle);
                    return false;
                }
            }
            IframeHandle::InProcess(ip) => ip.pipeline.runtime.install_window_routes(routes),
        }
        true
    }

    /// Tell every frame thread that this thread reads nothing until the returned end is
    /// dropped.
    pub(in crate::content) fn stop_reading(&self) -> Sender<Infallible> {
        let (end, open) = crossbeam_channel::bounded(0);
        for entry in self.entries.values() {
            if let IframeHandle::OutOfProcess(oop) = &entry.handle {
                let _ = oop.channel.send(BrowserToIframe::ParentWaits(open.clone()));
            }
        }
        end
    }

    /// Remove an iframe entry, returning it if present.
    pub fn remove(&mut self, entity: Entity, dom: &mut EcsDom) -> Option<IframeEntry> {
        let entry = self.entries.remove(&entity)?;
        self.record_end(entity, &entry, dom);
        Some(entry)
    }

    /// Record that the document of `entry` is shown no more, under the id that the entry
    /// was registered with. Its element can have another one by now, or none.
    fn record_end(&mut self, entity: Entity, entry: &IframeEntry, dom: &mut EcsDom) {
        dom.unregister_iframe_document(entity);
        if let Some(navigable) = &entry.navigable {
            self.changes.push((navigable.clone(), FrameChange::Ended));
        }
    }

    /// Record that the frame at `entity` shows `list`.
    fn show(&mut self, dom: &elidex_ecs::EcsDom, entity: Entity, list: Arc<DisplayList>) {
        let entry = self
            .get(entity)
            .filter(|entry| entry.is_current(dom, entity));
        if let Some(navigable) = entry.and_then(|entry| entry.navigable.clone()) {
            self.changes.push((navigable, FrameChange::Shows(list)));
        }
    }

    /// Take the changes for the message that carries them to the browser thread.
    pub(in crate::content) fn take_changes(&mut self) -> Vec<(NavigableId, FrameChange)> {
        std::mem::take(&mut self.changes)
    }

    /// Get a reference to an iframe entry.
    #[must_use]
    pub fn get(&self, entity: Entity) -> Option<&IframeEntry> {
        self.entries.get(&entity)
    }

    /// Get a mutable reference to an iframe entry.
    pub fn get_mut(&mut self, entity: Entity) -> Option<&mut IframeEntry> {
        self.entries.get_mut(&entity)
    }

    /// Iterate over all iframe entries.
    pub fn iter(&self) -> impl Iterator<Item = (&Entity, &IframeEntry)> {
        self.entries.iter()
    }

    /// Iterate over all iframe entries mutably.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Entity, &mut IframeEntry)> {
        self.entries.iter_mut()
    }

    /// Number of registered iframes.
    #[must_use]
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the registry is empty.
    #[must_use]
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Drain the display channels. Window tasks have a document-owned queue. Of each channel
    /// this reads what it holds now: a thread that is refused asks again at once, and an
    /// answer to each would keep this from ending.
    pub fn drain_frames(&mut self, dom: &elidex_ecs::EcsDom, system_visible: bool) {
        for (&entity, entry) in &mut self.entries {
            let current = entry.is_current(dom, entity);
            let IframeHandle::OutOfProcess(oop) = &mut entry.handle else {
                continue;
            };
            for _ in 0..oop.channel.len() {
                let Ok(message) = oop.channel.try_recv() else {
                    break;
                };
                match message {
                    IframeToBrowser::RequestFrame(generation) => {
                        oop.frame_requested = Some(generation);
                        oop.answer_frame_request(current, system_visible);
                    }
                    // The page does not paint a frame that has its own thread, and does not
                    // render for it (`#11-oop-iframe-parent-rerender-on-child-frame`).
                    IframeToBrowser::Picture(update) => drop(update),
                    IframeToBrowser::WantsAnimationFrame(wanted) => {
                        oop.needs_animation_frame = wanted;
                    }
                    IframeToBrowser::DocumentLoaded(generation) => {
                        self.finished_documents.push((entity, generation));
                    }
                }
                #[cfg(test)]
                AFTER_READ.with_borrow_mut(|hook| hook.iter_mut().for_each(|hook| hook()));
            }
            // A thread that is gone asks for nothing.
            if oop.is_gone() {
                oop.needs_animation_frame = false;
                oop.frame_requested = None;
            }
        }
    }

    /// Start a rendering opportunity for the frames elsewhere: each can have one admission
    /// for it, and a request that waits gets it now.
    pub(in crate::content) fn start_opportunity(&mut self, dom: &elidex_ecs::EcsDom) {
        for (&entity, entry) in &mut self.entries {
            let current = entry.is_current(dom, entity);
            if let IframeHandle::OutOfProcess(oop) = &mut entry.handle {
                oop.admitted = false;
                oop.answer_frame_request(current, true);
            }
        }
    }

    /// Take every entry out. The parent document accepts no more messages from the frames,
    /// and nothing of theirs waits.
    fn take_all(&mut self, dom: &mut EcsDom) -> HashMap<Entity, IframeEntry> {
        self.inbox.disconnect_all();
        self.lazy_pending.clear();
        self.finished_documents.clear();
        let entries = std::mem::take(&mut self.entries);
        for (&entity, entry) in &entries {
            self.record_end(entity, entry, dom);
        }
        entries
    }

    /// Destroy all iframes without any event.
    pub(in crate::content) fn destroy_all(&mut self, dom: &mut EcsDom) {
        for entry in self.take_all(dom).into_values() {
            destroy_iframe_handle(entry.handle);
        }
    }

    /// The entry of `entity`, if its element is still connected as it was registered.
    fn current_mut(
        &mut self,
        dom: &elidex_ecs::EcsDom,
        entity: Entity,
    ) -> Option<&mut IframeEntry> {
        self.get_mut(entity)
            .filter(|entry| entry.is_current(dom, entity))
    }

    // --- Finished documents ---

    /// Whether a `load` event is still to fire at a frame element.
    pub(in crate::content) fn has_finished_documents(&self) -> bool {
        !self.finished_documents.is_empty()
    }

    // --- Lazy loading management ---

    /// Add an entity to the lazy-pending list.
    pub fn add_lazy_pending(&mut self, entity: Entity, navigable: NavigableId) {
        let pending = (entity, navigable);
        if !self.lazy_pending.contains(&pending) {
            self.lazy_pending.push(pending);
        }
    }

    /// Remove a single entity from the lazy-pending list.
    pub fn remove_lazy_pending(&mut self, entity: Entity) {
        self.lazy_pending.retain(|&(e, _)| e != entity);
    }

    /// Whether there are any lazy-pending entities.
    #[must_use]
    pub fn has_lazy_pending(&self) -> bool {
        !self.lazy_pending.is_empty()
    }

    /// Iterate over lazy-pending entities.
    pub fn lazy_pending_iter(&self) -> impl Iterator<Item = &Entity> {
        self.lazy_pending.iter().map(|(entity, _)| entity)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod frame_network_tests;
#[cfg(test)]
mod unload_prompt_tests;
#[cfg(test)]
mod unload_tests;

#[cfg(test)]
#[test]
fn replacing_a_registration_invalidates_a_queued_load_on_the_same_connection() {
    use super::test_support::{
        base, build_test_content_state_with_url, entity, eval, probe_body_attr,
    };
    for change in ["src", "srcdoc", "target"] {
        let (mut state, _browser) = build_test_content_state_with_url(
            "<body><iframe id=f name=child></iframe><a id=link href=next target=child>go</a>",
            base(),
        );
        let frame = entity(&state, "f");
        let page = &mut state.pipeline;
        let connection = page.dom.iframe_navigable(frame).unwrap();
        let old = page.dom.iframe_registration_lifetime(frame);
        assert_eq!(old.strong_count(), 1);
        eval(page,"document.getElementById('f').addEventListener('load', () => document.body.setAttribute('late','yes'))");
        page.runtime.queue_frame_load(&page.dom, frame);
        if change == "target" {
            let link = entity(&state, "link");
            super::link_nav::perform_link_default_navigation(&mut state, link, true);
        } else {
            page.dom.set_attribute(frame, change, "next");
            assert!(rescan_iframes_by_diff(&mut state));
        }
        let page = &mut state.pipeline;
        assert_eq!(page.dom.iframe_navigable(frame), Some(connection));
        assert_eq!(old.strong_count(), 0, "{change}");
        assert_eq!(
            page.dom.iframe_registration_lifetime(frame).strong_count(),
            1
        );
        assert!(page.run_queued_tasks());
        assert_eq!(probe_body_attr(page, "late"), None, "{change}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_navigation::NavigationController;

    fn make_test_entry() -> (Entity, IframeEntry) {
        let pipeline = crate::build_pipeline_interactive("", "");
        let entity = pipeline.document;
        let handle = IframeHandle::InProcess(Box::new(InProcessIframe {
            pipeline,
            pixels: false,
            nav_controller: NavigationController::new(),
        }));
        (
            entity,
            IframeEntry {
                handle,
                navigable: None,
                loaded_src: None,
                loaded_srcdoc: None,
            },
        )
    }

    #[test]
    fn iframe_registry_insert_remove() {
        let mut registry = IframeRegistry::new();
        assert!(registry.is_empty());

        let (_, entry) = make_test_entry();
        let mut dom = EcsDom::new();
        let entity =
            dom.create_element_ownerless_fixture("iframe", elidex_ecs::Attributes::default());
        registry.activate(
            entity,
            entry,
            true,
            crate::content::test_support::capture_routes().0,
            &mut dom,
        );

        assert_eq!(registry.len(), 1);
        assert!(registry.get(entity).is_some());

        let removed = registry.remove(entity, &mut dom);
        assert!(removed.is_some());
        assert!(registry.is_empty());
    }

    #[test]
    fn iframe_registry_drain_empty() {
        let mut registry = IframeRegistry::new();
        registry.drain_frames(&elidex_ecs::EcsDom::new(), true);
        assert!(registry.inbox.take().is_empty());
    }

    #[test]
    fn iframe_registry_destroy_empty() {
        let mut registry = IframeRegistry::new();
        registry.destroy_all(&mut EcsDom::new());
    }

    #[test]
    fn iframe_registry_iter() {
        let mut registry = IframeRegistry::new();
        let (_, entry) = make_test_entry();
        let mut dom = EcsDom::new();
        let entity =
            dom.create_element_ownerless_fixture("iframe", elidex_ecs::Attributes::default());
        registry.activate(
            entity,
            entry,
            true,
            crate::content::test_support::capture_routes().0,
            &mut dom,
        );

        let count = registry.iter().count();
        assert_eq!(count, 1);
    }

    #[test]
    fn lazy_pending_management() {
        let mut registry = IframeRegistry::new();
        let (entity, _) = make_test_entry();

        assert!(!registry.has_lazy_pending());
        let id = NavigableId::fresh();
        registry.add_lazy_pending(entity, id.clone());
        assert!(registry.has_lazy_pending());

        // Duplicate add is idempotent.
        registry.add_lazy_pending(entity, id);
        assert_eq!(registry.lazy_pending_iter().count(), 1);

        registry.remove_lazy_pending(entity);
        assert!(!registry.has_lazy_pending());
    }
}
