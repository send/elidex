//! A new live Document gets a fresh identity even on history reconstruction.

pub(crate) use elidex_script_session::DocumentGeneration;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DocumentActivation {
    pub generation: DocumentGeneration,
    pub visible: bool,
    pub defer_until_registered: bool,
}

use crate::{PipelineResult, PreEvalFrameState};
use elidex_plugin::Size;
use std::{rc::Rc, sync::Arc};

/// Deferred inputs for deriving a (sub-)frame's [`PreEvalFrameState`] **after** the
/// document loads — used by the URL-loading rebuild (`build_pipeline_from_url`,
/// the OOP iframe `Navigate` path) where the origin must come from the final
/// post-redirect `loaded.url`, not the requested URL (S5-4b F-a/F-c). The
/// srcdoc / inherited-origin paths derive their origin before the build and
/// pass a fully-formed [`PreEvalFrameState`] instead. An error document takes
/// these facts too, with an opaque origin of its own.
#[derive(Clone)]
pub struct PreEvalFrameInputs {
    /// Parsed `sandbox` attribute flag set (`unsandboxed()` = no `sandbox`
    /// attribute).
    pub sandbox_flags: elidex_plugin::SandboxingFlagSet,
    /// Whether this is a `credentialless` iframe (opaques the origin).
    pub credentialless: bool,
    /// Iframe nesting depth.
    pub iframe_depth: usize,
    /// Referrer URL (parent document URL); carried across the rebuild unchanged.
    pub referrer: Option<url::Url>,
}

// `PreEvalFrameInputs::into_pre_eval_state` (the post-redirect origin
// derivation) lives in `content/iframe/load.rs`, beside the `apply_sandbox_origin`
// policy it applies — see that module. Keeping the derivation next to its policy
// lets `apply_sandbox_origin` stay private to `content/iframe`; the URL-loading
// builder below (`build_pipeline_from_url`) invokes the resolver by method
// dispatch rather than reaching up into the sandbox-origin policy.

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

/// Load a URL in a visible standalone window.
pub fn build_pipeline_from_url(
    url: &url::Url,
    viewport: elidex_plugin::Size,
    pre_eval_state: Option<PreEvalFrameInputs>,
) -> Result<PipelineResult, elidex_navigation::LoadError> {
    build_pipeline_from_url_for_activation(
        url,
        viewport,
        DocumentActivation::new(true),
        pre_eval_state,
    )
}

pub(crate) fn build_url_with_handle(
    url: &url::Url,
    viewport: elidex_plugin::Size,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameInputs>,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    cookie_jar: Arc<elidex_net::CookieJar>,
) -> Result<PipelineResult, elidex_navigation::LoadError> {
    let sandbox_flags = pre_eval_state
        .as_ref()
        .map_or(elidex_plugin::SandboxingFlagSet::unsandboxed(), |inputs| {
            inputs.sandbox_flags
        });
    let loaded = elidex_navigation::load_document(url, &network_handle, None, sandbox_flags)?;
    // Derive the frame security from the post-redirect loaded URL: the origin
    // (and its credentialless/sandbox opaqueness) is a property of the document
    // that actually loaded, not of the requested URL (F-a/F-c).
    let pre_eval_state = pre_eval_state.map(|inputs| inputs.into_pre_eval_state(&loaded.url));
    let font_db = Arc::new(elidex_text::FontDatabase::new());
    // Standalone mode is still a real browser window: persist `localStorage` to
    // the default on-disk profile (origin-scoped) rather than the per-VM in-memory
    // fallback (F14 / §4.3.3).
    let web_storage = Arc::new(elidex_storage_core::WebStorageManager::with_default_profile());
    Ok(crate::pipeline::build_pipeline_from_loaded_for_activation(
        loaded,
        network_handle,
        font_db,
        Some(cookie_jar),
        Some(web_storage),
        viewport,
        // Standalone (no window) → default device facts (1× / Light).
        crate::ipc::DeviceFacts::default(),
        activation,
        pre_eval_state,
        // Standalone URL load → no traversal → no `history.state` seed.
        None,
    ))
}

/// Build a pipeline from a URL.
///
/// Spawns a temporary Network Process broker to load the document (standalone mode).
/// Content threads should use `build_pipeline_from_loaded` with a proper `NetworkHandle`.
///
/// `pre_eval_state` is `Some` on the OOP iframe thread's `Navigate` re-build
/// (`content/iframe/thread.rs`). It carries [`PreEvalFrameInputs`] rather than
/// a fully-formed `PreEvalFrameState` because the frame's origin must be derived
/// from the **post-redirect** `loaded.url` (S5-4b F-a/F-c): this builder resolves
/// the fetch (following redirects) and only then computes
/// `PreEvalFrameState.origin = apply_sandbox_origin(from_url(loaded.url), flags,
/// credentialless)` — the same derivation the initial OOP load performs — before
/// installing it at the pre-eval chokepoint (see [`PreEvalFrameState`]). Standalone
/// top-level callers pass `None` (URL-derived origin, unsandboxed).
pub(crate) fn build_pipeline_from_url_for_activation(
    url: &url::Url,
    viewport: Size,
    activation: crate::DocumentActivation,
    pre_eval_state: Option<PreEvalFrameInputs>,
) -> Result<PipelineResult, elidex_navigation::LoadError> {
    // Standalone mode: use a disconnected handle for pipeline (no broker).
    // load_document still routes through NetworkHandle::fetch_blocking which
    // returns "network process disconnected" for disconnected handles, so
    // we create a temporary broker for standalone URL loading.
    let np = elidex_net::broker::spawn_network_process(elidex_net::NetClient::new());
    let network_handle = Rc::new(np.create_renderer_handle());
    let mut result = crate::document_activation::build_url_with_handle(
        url,
        viewport,
        activation,
        pre_eval_state,
        network_handle,
        Arc::clone(np.cookie_jar()),
    )?;
    result.broker_keepalive = Some(np);
    Ok(result)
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
