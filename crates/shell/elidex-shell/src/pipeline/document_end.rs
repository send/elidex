//! How a document ends: `unload` (the event, then destroy, HTML §7.5.9) or `destroy`
//! (no event, HTML §7.5.10); and the order of `beforeunload` and `unload` over a
//! document and its frames.

use elidex_plugin::{sandbox::modals_allowed, EventPayload};
use elidex_script_session::{
    DispatchEvent, HostDriver, IdbVersionChangeRequest, ScriptContext, StorageChange,
};

use super::flush_with_ce_reactions;
use super::lifecycle::dispatch_event_bracketed;
use crate::PipelineResult;

/// What a document's scripts queued for the shell to hand on. The queues end with the
/// document.
#[must_use]
#[derive(Default)]
pub(crate) struct QueuedForOthers {
    pub(crate) storage_changes: Vec<StorageChange>,
    pub(crate) idb_versionchange_requests: Vec<IdbVersionChangeRequest>,
    pub(crate) sw_client_requests: Vec<elidex_api_sw::SwClientRequest>,
    /// The URL of the document that queued `sw_client_requests`.
    pub(crate) url: Option<url::Url>,
    /// Whether script asked for the focus of the window.
    pub(crate) focus: bool,
}

impl PipelineResult {
    /// Take what this document queued for others.
    pub(crate) fn take_queued_for_others(&mut self) -> QueuedForOthers {
        let url = self.runtime.current_url();
        QueuedForOthers {
            storage_changes: self.runtime.take_pending_storage_changes(),
            idb_versionchange_requests: self.runtime.take_pending_idb_versionchange_requests(),
            // A document without a URL cannot own service worker requests.
            sw_client_requests: if url.is_some() {
                self.runtime.drain_sw_client_requests()
            } else {
                Vec::new()
            },
            url,
            focus: self.runtime.take_pending_focus(),
        }
    }

    /// Ask whether this document can be unloaded (HTML §7.4.2.4 *checking if
    /// unloading is canceled*): its `beforeunload`, then `frames`, which is given the
    /// document as the listeners left it. Returns whether this document wants a prompt,
    /// and what `frames` returns: that can hold frame threads, which go on when it is
    /// dropped.
    #[must_use]
    pub(crate) fn ask_to_unload<F>(&mut self, frames: impl FnOnce(&mut Self) -> F) -> (bool, F) {
        let wants_prompt = self.fire_beforeunload();
        (wants_prompt, frames(self))
    }

    /// Unload this document and its frames (HTML §7.5.9 *unload a document and its
    /// descendants*): `frames`, then this document. Returns what [`Self::unload`]
    /// returns.
    pub(crate) fn unload_with_frames(&mut self, frames: impl FnOnce(&mut Self)) -> QueuedForOthers {
        frames(self);
        self.unload()
    }

    /// *Steps to fire beforeunload* (HTML §7.4.2.4) on this document. Returns whether it
    /// wants a prompt: the second, third and fourth condition of step 6. The other two are
    /// for the caller, which asks the user once for all documents. Nothing for a destroyed
    /// document, which wants none.
    #[must_use]
    pub(crate) fn fire_beforeunload(&mut self) -> bool {
        if self.is_destroyed() {
            return false;
        }
        let mut event = DispatchEvent::new("beforeunload", self.window_target());
        event.payload = EventPayload::BeforeUnload {
            return_value: String::new(),
        };
        event.cancelable = true;
        event.bubbles = false;
        // The document can stay, as its listeners left it.
        self.with_baseline(|document| document.fire_while_unloading(&mut event));

        let asked_for = event.flags.default_prevented
            || matches!(
                &event.payload,
                EventPayload::BeforeUnload { return_value } if !return_value.is_empty()
            );
        modals_allowed(self.runtime.sandbox_flags()) && self.has_sticky_activation() && asked_for
    }

    /// *Unload* a Document (HTML §7.5.9): the `unload` event, then destroy. Nothing for
    /// a destroyed document. Returns what the document's scripts had queued for others,
    /// for the caller to hand on.
    pub(crate) fn unload(&mut self) -> QueuedForOthers {
        if self.is_destroyed() {
            return QueuedForOthers::default();
        }
        self.fire_unload();
        // Each queue is taken after the last thing that adds to it. For the storage
        // changes and the service worker requests that is the event, and the release
        // empties the latter. The release runs the deletions that still wait, and each
        // sends a `versionchange` (IndexedDB §5.3 step 6).
        let mut queued = self.take_queued_for_others();
        self.destroy();
        queued
            .idb_versionchange_requests
            .extend(self.runtime.take_pending_idb_versionchange_requests());
        queued
    }

    fn fire_unload(&mut self) {
        let mut event = DispatchEvent::new("unload", self.window_target());
        event.bubbles = false;
        event.cancelable = false;
        // HTML §7.5.9 *unload* a Document, step 12: legacy target override flag set.
        event.legacy_target_override = true;
        self.fire_while_unloading(&mut event);
    }

    /// The event target is the Window, so window-registered listeners run; the script
    /// context binds to the document, as for the `resize` dispatch.
    fn window_target(&self) -> elidex_ecs::Entity {
        self.runtime.window_entity().unwrap_or(self.document)
    }

    fn fire_while_unloading(&mut self, event: &mut DispatchEvent) {
        self.dom.set_unloading(self.document, true);
        dispatch_event_bracketed(
            &mut self.runtime,
            &mut self.session,
            &mut self.dom,
            self.document,
            event,
        );
        flush_with_ce_reactions(
            &mut self.runtime,
            &mut self.session,
            &mut self.dom,
            self.document,
        );
        self.dom.set_unloading(self.document, false);
    }

    /// Destroy this document without any event (HTML §7.5.10 *destroy a document*).
    /// Idempotent.
    pub(crate) fn destroy(&mut self) {
        self.backgrounds = None;
        self.dom.mark_destroyed(self.document);
        self.teardown_document();
        self.font_db.retire_document();
    }

    /// Whether this document is destroyed.
    pub(crate) fn is_destroyed(&self) -> bool {
        self.dom.is_destroyed(self.document)
    }

    /// Release this document's browsing-context-scoped resources (force-close
    /// WS/SSE connections + terminate dedicated workers). Not inside a
    /// bracket: `HostDriver::teardown_document` opens and closes its own.
    /// Idempotent.
    #[allow(unsafe_code)]
    fn teardown_document(&mut self) {
        self.clear_document_animations();
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: `ctx` borrows `self.session` / `self.dom` exclusively for this
        // call and nothing else accesses them meanwhile — the `with_bound`
        // unaliased contract, upheld here because the call is synchronous and
        // terminal.
        unsafe {
            self.runtime.teardown_document(&mut ctx);
        }
    }
}
