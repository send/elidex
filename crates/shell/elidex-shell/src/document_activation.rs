//! A new live Document gets a fresh identity even on history reconstruction.

pub(crate) use elidex_script_session::DocumentGeneration;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DocumentActivation {
    pub generation: DocumentGeneration,
    pub visible: bool,
    pub defer_until_registered: bool,
}

use crate::{PipelineResult, PreEvalFrameState};
use elidex_navigation::Embedding;
use elidex_plugin::{SandboxingFlagSet, Size};
use std::{rc::Rc, sync::Arc};

/// Deferred inputs for deriving a (sub-)frame's [`PreEvalFrameState`] **after** the
/// document loads — used by the URL-loading rebuild (`prepare_url_with_handle`,
/// the OOP iframe `Navigate` path) where the origin must come from the final
/// post-redirect `loaded.url`, not the requested URL (S5-4b F-a/F-c). The
/// srcdoc / inherited-origin paths derive their origin before the build and
/// pass a fully-formed [`PreEvalFrameState`] instead.
#[derive(Clone)]
pub(crate) struct PreEvalFrameInputs {
    /// Parsed `sandbox` attribute flag set (`unsandboxed()` = no `sandbox`
    /// attribute).
    pub sandbox_flags: SandboxingFlagSet,
    /// Whether this is a `credentialless` iframe (opaques the origin).
    pub credentialless: bool,
    /// Iframe nesting depth.
    pub iframe_depth: usize,
    /// Referrer URL (parent document URL); carried across the rebuild unchanged.
    pub referrer: Option<url::Url>,
    /// The top-level creation URL of the frame's Document, carried across the
    /// rebuild unchanged.
    pub top_level_creation_url: Option<url::Url>,
    /// The origin of the parent's document, for the framing check. A copy of the
    /// parent runtime's origin, which its URL does not always give.
    pub parent_origin: elidex_plugin::SecurityOrigin,
}

// `PreEvalFrameInputs::embedding` (the framing check) and
// `PreEvalFrameInputs::into_pre_eval_state` (the post-redirect origin
// derivation) live in `content/iframe/load.rs`, beside the `apply_sandbox_origin`
// policy they apply — see that module. Keeping them next to their policy
// lets `apply_sandbox_origin` stay private to `content/iframe`; the URL-loading
// builder below (`prepare_url_with_handle`) invokes them by method
// dispatch rather than reaching up into the sandbox-origin policy.

/// What a URL is loaded into.
pub(crate) enum UrlLoadTarget {
    /// A top-level document: URL-derived origin, unsandboxed, no framing check.
    TopLevel,
    /// The document of a frame with these facts.
    Framed(Box<PreEvalFrameInputs>),
}

/// Activate a loaded top-level document in a visible window.
#[allow(clippy::too_many_arguments)]
pub fn build_pipeline_from_loaded(
    loaded: elidex_navigation::LoadedDocument,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    font_db: Arc<elidex_text::FontDatabase>,
    cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
    viewport: elidex_plugin::Size,
    device_facts: crate::ipc::DeviceFacts,
    pre_eval_state: Option<PreEvalFrameState>,
    history_state: Option<Vec<u8>>,
) -> PipelineResult {
    crate::pipeline::build_pipeline_from_loaded_for_activation(
        loaded,
        network_handle,
        font_db,
        cookie_jar,
        web_storage,
        viewport,
        device_facts,
        DocumentActivation::new(true),
        pre_eval_state,
        history_state,
    )
}

/// Load a URL in a visible standalone window. `None` if the answer makes no document
/// ([`DocumentResponse::accept`](elidex_navigation::DocumentResponse::accept)).
pub fn build_pipeline_from_url(
    url: &url::Url,
    viewport: elidex_plugin::Size,
) -> Result<Option<PipelineResult>, elidex_navigation::LoadError> {
    // A standalone load owns a profile for the lifetime of its storage handle.
    let web_storage = match elidex_storage_core::ProfileRoot::resolve() {
        Ok(profile) => {
            let storage = elidex_storage_core::OriginStorageManager::new(profile);
            Some(Arc::clone(storage.web_storage()))
        }
        Err(error) => {
            tracing::warn!(%error, "Cannot create a temporary profile, using in-memory storage");
            None
        }
    };
    prepare_url_for_activation(
        url,
        viewport,
        DocumentActivation::new(true),
        UrlLoadTarget::TopLevel,
        web_storage,
    )
    .map(|candidate| candidate.map(|publish| publish()))
}

/// Accept a response without starting any subresource requests. The returned
/// operation owns the response and the resources needed to publish it.
pub(crate) fn prepare_url_with_handle(
    url: &url::Url,
    viewport: elidex_plugin::Size,
    activation: crate::DocumentActivation,
    target: UrlLoadTarget,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    cookie_jar: Arc<elidex_net::CookieJar>,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
) -> Result<Option<impl FnOnce() -> PipelineResult>, elidex_navigation::LoadError> {
    let (embedding, sandbox_flags) = match &target {
        UrlLoadTarget::TopLevel => (Embedding::TopLevel, SandboxingFlagSet::unsandboxed()),
        UrlLoadTarget::Framed(inputs) => (inputs.embedding(), inputs.sandbox_flags),
    };
    let Some(accepted) =
        elidex_navigation::receive_document(url, None, &network_handle)?.accept(embedding)?
    else {
        return Ok(None);
    };
    Ok(Some(move || {
        let loaded = elidex_navigation::publish_document(accepted, &network_handle, sandbox_flags);
        // Derive the frame security from the post-redirect loaded URL: the origin
        // (and its credentialless/sandbox opaqueness) is a property of the document
        // that actually loaded, not of the requested URL (F-a/F-c).
        let pre_eval_state = match target {
            UrlLoadTarget::TopLevel => None,
            UrlLoadTarget::Framed(inputs) => Some(inputs.into_pre_eval_state(&loaded.url)),
        };
        let font_db = Arc::clone(elidex_text::FontDatabase::system());
        crate::pipeline::build_pipeline_from_loaded_for_activation(
            loaded,
            network_handle,
            font_db,
            Some(cookie_jar),
            web_storage,
            viewport,
            // Standalone (no window) → default device facts (1× / Light).
            crate::ipc::DeviceFacts::default(),
            activation,
            pre_eval_state,
            // Standalone URL load → no traversal → no `history.state` seed.
            None,
        )
    }))
}

/// Build a pipeline from a URL.
///
/// Spawns a temporary Network Process broker to load the document (standalone mode).
/// Content threads should use `build_pipeline_from_loaded` with a proper `NetworkHandle`.
///
/// `target` is [`UrlLoadTarget::Framed`] on the OOP iframe thread's `Navigate` re-build
/// (`content/iframe/thread.rs`). It carries [`PreEvalFrameInputs`] rather than
/// a fully-formed `PreEvalFrameState` because the frame's origin must be derived
/// from the **post-redirect** `loaded.url` (S5-4b F-a/F-c): this builder resolves
/// the fetch (following redirects) and only then computes
/// `PreEvalFrameState.origin = apply_sandbox_origin(from_url(loaded.url), flags,
/// credentialless)` — the same derivation the initial OOP load performs — before
/// installing it at the pre-eval chokepoint (see [`PreEvalFrameState`]). Standalone
/// top-level callers pass [`UrlLoadTarget::TopLevel`].
pub(crate) fn prepare_url_for_activation(
    url: &url::Url,
    viewport: Size,
    activation: crate::DocumentActivation,
    target: UrlLoadTarget,
    web_storage: Option<Arc<elidex_storage_core::WebStorageManager>>,
) -> Result<Option<impl FnOnce() -> PipelineResult>, elidex_navigation::LoadError> {
    // Standalone mode: use a disconnected handle for pipeline (no broker).
    // receive_document still routes through NetworkHandle::fetch_blocking which
    // returns "network process disconnected" for disconnected handles, so
    // we create a temporary broker for standalone URL loading.
    let np = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let network_handle = Rc::new(np.create_renderer_handle());
    let result = prepare_url_with_handle(
        url,
        viewport,
        activation,
        target,
        network_handle,
        Arc::clone(np.cookie_jar()),
        web_storage,
    )?;
    Ok(result.map(|publish| {
        move || {
            let mut pipeline = publish();
            pipeline.broker_keepalive = Some(np);
            pipeline
        }
    }))
}

impl DocumentActivation {
    /// Delay initial script and lifecycle delivery until the owner installs the pipeline.
    pub fn after_publication(mut self) -> Self {
        self.defer_until_registered = true;
        self
    }

    pub fn new(visible: bool) -> Self {
        Self {
            generation: DocumentGeneration::fresh(),
            visible,
            defer_until_registered: false,
        }
    }
}
