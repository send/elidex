//! Iframe types: IPC messages, handle types, metadata, and load context.

use std::thread::JoinHandle;

use crossbeam_channel::Select;
use elidex_navigation::NavigationController;
use elidex_plugin::{SecurityOrigin, Size};
use elidex_render::PictureUpdate;

use crate::ipc::LocalChannel;
use crate::PipelineResult;

// ---------------------------------------------------------------------------
// IPC message types for cross-origin iframe communication
// ---------------------------------------------------------------------------

/// Messages sent from the parent content thread to a cross-origin iframe thread.
#[derive(Debug)]
#[allow(dead_code)] // Variants constructed by parent thread for IPC dispatch.
pub enum BrowserToIframe {
    /// Published endpoint may now run parser scripts with the captured system input.
    Activate {
        visible: bool,
        routes: elidex_script_session::WindowRoutes,
    },
    VisibilityChanged {
        generation: crate::DocumentGeneration,
        visible: bool,
    },
    FrameAdmission {
        generation: crate::DocumentGeneration,
        admitted: bool,
    },
    /// Navigate the iframe to a new URL.
    Navigate {
        url: url::Url,
        activation: crate::DocumentActivation,
    },
    /// Mouse click at iframe-local coordinates.
    MouseClick(crate::ipc::MouseClickEvent),
    /// Key event (keydown or keyup).
    KeyEvent {
        /// DOM event type ("keydown" or "keyup").
        event_type: String,
        /// DOM key value.
        key: String,
        /// DOM code value.
        code: String,
        /// Whether this is a repeat event.
        repeat: bool,
        /// Modifier keys.
        mods: crate::ipc::ModifierState,
    },
    /// Viewport size changed.
    SetViewport(Size),
    /// The user activation of the tree was consumed (HTML §6.4.2).
    ConsumeUserActivation,
    /// Ask whether the Window has transient activation.
    #[cfg(test)]
    TestTransientActivation(crossbeam_channel::Sender<bool>),
    /// Stimulate the child Window listener in visibility tests only.
    #[cfg(test)]
    TestWindowMessage {
        /// JSON-serialized message data.
        data: String,
        /// Sender's serialized origin.
        origin: String,
    },
    /// Fire `beforeunload` at the document, then answer. A thread that ends without an
    /// answer closes the channel.
    BeforeUnload(crossbeam_channel::Sender<FrameAnswer>),
    /// The parent waits for the user and reads nothing until the other end is dropped.
    ParentWaits(crossbeam_channel::Receiver<std::convert::Infallible>),
    /// Unload the document and end the thread.
    Unload,
    /// Destroy the document without any event and end the thread.
    Shutdown,
}

/// What a frame thread answers to [`BrowserToIframe::BeforeUnload`].
#[derive(Debug)]
pub enum FrameAnswer {
    /// The document wants no prompt, and its thread goes on.
    Continue,
    /// The document wants a prompt. Its event loop is paused (HTML §7.4.2.4 *steps to fire
    /// beforeunload* step 6.4.1): the thread stands still until this end is dropped.
    /// Nothing is ever sent on it.
    WantsPrompt(crossbeam_channel::Sender<std::convert::Infallible>),
}

/// Messages sent from a cross-origin iframe thread to the parent content thread.
#[derive(Debug)]
pub enum IframeToBrowser {
    /// Request permission to sample this live document at the next opportunity.
    RequestFrame(crate::DocumentGeneration),
    /// The document's new display list, as the page's list of its own picture.
    Picture(PictureUpdate),
    /// Whether the document needs an animation frame. Sent when the answer is not the
    /// one told last, which is `true` for a new thread.
    WantsAnimationFrame(bool),
    /// The document of this generation has run its initial scripts: it has
    /// finished loading.
    DocumentLoaded(crate::DocumentGeneration),
}

// ---------------------------------------------------------------------------
// Iframe handle types
// ---------------------------------------------------------------------------

/// Same-origin iframe: runs in the parent content thread with direct access.
#[allow(dead_code)] // Fields read by iframe event routing and lifecycle management.
pub struct InProcessIframe {
    /// Full rendering pipeline (DOM, JS, styles, layout, display list).
    pub pipeline: PipelineResult,
    /// The image turn changed pixels. A full update, if due, includes them.
    pub(super) pixels: bool,
    /// Independent navigation history for this iframe.
    pub nav_controller: NavigationController,
}

/// Cross-origin iframe: runs in a separate thread, communicates via IPC.
pub struct OutOfProcessIframe {
    pub(crate) generation: crate::DocumentGeneration,
    /// What the thread told last ([`IframeToBrowser::WantsAnimationFrame`]), `true`
    /// before it tells anything. `false` once the thread is gone.
    pub(crate) needs_animation_frame: bool,
    /// The request that waits for the next opportunity ([`IframeToBrowser::RequestFrame`]).
    pub(crate) frame_requested: Option<crate::DocumentGeneration>,
    /// Whether the frame had its admission for the last opportunity. There is one for each,
    /// also if two have the same time.
    pub(crate) admitted: bool,
    /// The size that the thread has: from the build, then [`BrowserToIframe::SetViewport`].
    pub(crate) sent_viewport: Size,
    /// IPC channel to the iframe thread.
    pub channel: LocalChannel<BrowserToIframe, IframeToBrowser>,
    /// Handle to the iframe's content thread.
    pub thread: Option<JoinHandle<()>>,
}

impl OutOfProcessIframe {
    /// Answer the request that waits, if the answer is due. A document that is not
    /// `current` is refused at once. Any other one is admitted once for each opportunity of
    /// a visible tab, and waits otherwise. An admission does not move the frame clock.
    pub(super) fn answer_frame_request(&mut self, current: bool, system_visible: bool) {
        let Some(generation) = self.frame_requested else {
            return;
        };
        let current = current && generation == self.generation;
        if current && (self.admitted || !system_visible) {
            return;
        }
        self.frame_requested = None;
        self.admitted |= current;
        let _ = self.channel.send(BrowserToIframe::FrameAdmission {
            generation,
            admitted: current,
        });
    }

    /// Whether the thread is gone and its last message is read.
    pub(super) fn is_gone(&self) -> bool {
        let mut select = Select::new();
        self.channel.register(&mut select);
        // In this order: what arrives in between is in the channel.
        select.try_ready().is_ok() && self.channel.is_empty()
    }
}

/// Iframe handle: dispatches to in-process or out-of-process implementation
/// based on the origin relationship with the parent document.
pub enum IframeHandle {
    /// Same-origin iframe: parent thread owns the `PipelineResult` directly.
    /// Boxed to avoid large size difference between variants (`PipelineResult` is ~1.7KB).
    InProcess(Box<InProcessIframe>),
    /// Cross-origin iframe: separate thread with IPC communication.
    OutOfProcess(OutOfProcessIframe),
}

/// An iframe entry stored in the `IframeRegistry`.
pub struct IframeEntry {
    /// Connection for which the parent registered this child navigable.
    pub(in crate::content) navigable: Option<elidex_ecs::NavigableId>,
    /// Handle to the iframe's pipeline (in-process or out-of-process).
    pub handle: IframeHandle,
    /// The `src` of the `IframeData` this entry was loaded from — the baseline the
    /// §4.3.8 `rescan_iframes_by_diff` full-document walk compares the live
    /// `IframeData.src` against to detect a re-navigation ("process the iframe
    /// attributes"). Stamped at registration (`register_iframe_entry`) from the
    /// exact `IframeData` used to load, replacing the record-driven
    /// `MutationKind::Attribute` `src`/`srcdoc` detection that starves under the VM.
    pub loaded_src: Option<elidex_plugin::DomString>,
    /// The `srcdoc` of the `IframeData` this entry was loaded from — the srcdoc
    /// analog of [`Self::loaded_src`] (both `src` and `srcdoc` trigger a re-nav).
    pub loaded_srcdoc: Option<elidex_plugin::DomString>,
}

impl IframeEntry {
    /// The generation of the frame's document.
    pub(in crate::content) fn document_generation(&self) -> crate::DocumentGeneration {
        match &self.handle {
            IframeHandle::InProcess(ip) => ip.pipeline.generation,
            IframeHandle::OutOfProcess(oop) => oop.generation,
        }
    }

    pub(in crate::content) fn is_current(
        &self,
        dom: &elidex_ecs::EcsDom,
        entity: elidex_ecs::Entity,
    ) -> bool {
        self.navigable.is_some() && self.navigable == dom.iframe_navigable(entity)
    }
}

// ---------------------------------------------------------------------------
// IframeLoadContext
// ---------------------------------------------------------------------------

/// Context from the parent document needed to load an iframe.
pub struct IframeLoadContext<'a> {
    pub(super) activation: crate::DocumentActivation,
    pub(super) transition_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Security origin of the parent document.
    pub parent_origin: &'a SecurityOrigin,
    /// The referrer source of the parent document (Referrer Policy §8.3 step 3,
    /// "client", steps 2.3 and 2.4), from which a frame's `document.referrer` is
    /// computed. A `srcdoc` document takes it as its referrer source.
    pub parent_referrer_source: Option<url::Url>,
    /// The parent document's API base URL as the navigation started, for
    /// relative URL resolution. An `about:blank` or `about:srcdoc` document
    /// takes it as its about base URL.
    pub creator_base_url: url::Url,
    /// The CSP list of the initiator, the parent document, as the navigation started.
    /// An `about:blank` document takes it.
    pub initiator_csp_list: elidex_plugin::CspList,
    /// The CSP list of the parent document as the navigation params are made. An
    /// `about:srcdoc` document takes it.
    pub parent_csp_list: elidex_plugin::CspList,
    /// The top-level creation URL of the parent document's environment, which
    /// the frame's Document takes.
    pub top_level_creation_url: url::Url,
    /// Shared font database.
    pub font_db: std::sync::Arc<elidex_text::FontDatabase>,
    /// The parent document's network handle. What a frame loads with, and what the
    /// handles of its documents are siblings of, is chosen in `load_iframe`.
    pub network_handle: std::rc::Rc<elidex_net::broker::NetworkHandle>,
    /// The parent document's cookie jar.
    pub cookie_jar: Option<std::sync::Arc<elidex_net::CookieJar>>,
    /// The parent document's `localStorage` backend, which is process-wide
    /// (F14 / §4.3.3).
    pub web_storage: Option<std::sync::Arc<elidex_storage_core::WebStorageManager>>,
    /// Iframe nesting depth (for `MAX_IFRAME_DEPTH` enforcement).
    pub depth: usize,
    /// Shared CSS property registry.
    pub registry: std::sync::Arc<elidex_plugin::CssPropertyRegistry>,
    /// The parent's current device facts (dppx / color-scheme / geometry). These are **window /
    /// display** facts (the same for every browsing context sharing the output device),
    /// not iframe-box facts, so a sub-frame inherits the parent's — unlike the iframe's
    /// [`viewport`](Self::viewport). Seeded into the iframe
    /// bridge before its initial scripts so `devicePixelRatio` / `matchMedia` are correct
    /// from birth (C3), instead of defaulting to 1×/Light on a HiDPI/dark display.
    pub device_facts: crate::ipc::DeviceFacts,
    /// The content box of the `<iframe>`; the default size if it has no box.
    pub(super) viewport: Size,
}
