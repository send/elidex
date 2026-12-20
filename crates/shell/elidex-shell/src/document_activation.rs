//! A new live Document gets a fresh identity even on history reconstruction.

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DocumentGeneration(u64);

#[derive(Clone, Copy, Debug)]
pub(crate) struct DocumentActivation {
    pub generation: DocumentGeneration,
    pub visible: bool,
    pub defer_until_registered: bool,
}

use crate::{PipelineResult, PreEvalFrameInputs, PreEvalFrameState};
use std::{rc::Rc, sync::Arc};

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
    crate::pipeline::build_pipeline_from_url_for_activation(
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

impl DocumentActivation {
    /// Delay initial script and lifecycle delivery until the owner installs the pipeline.
    pub fn after_publication(mut self) -> Self {
        self.defer_until_registered = true;
        self
    }

    pub fn new(visible: bool) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            generation: DocumentGeneration(NEXT.fetch_add(1, Ordering::Relaxed)),
            visible,
            defer_until_registered: false,
        }
    }
}
