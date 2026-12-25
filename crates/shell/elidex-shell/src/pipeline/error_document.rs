//! The document a navigable shows when its navigation has no document to load
//! (HTML §7.4.5).

use std::rc::Rc;
use std::sync::Arc;

use elidex_plugin::{SandboxingFlagSet, SecurityOrigin};

/// The facts of a navigable that its error document takes. They outlive the document.
pub(crate) struct NavigableFacts {
    pub sandbox_flags: SandboxingFlagSet,
    pub credentialless: bool,
    pub iframe_depth: usize,
    pub referrer: Option<url::Url>,
}

/// Build the document a navigable shows when its navigation has no document to load:
/// no response, or a response that refuses framing (HTML §7.4.5).
///
/// It is empty, has a new opaque origin (HTML §7.5.7 step 1) and no URL.
#[allow(clippy::too_many_arguments)] // The build inputs of `build_pipeline_interactive_shared`.
pub(crate) fn error_document(
    navigable: NavigableFacts,
    font_db: Arc<elidex_text::FontDatabase>,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    registry: Arc<elidex_plugin::CssPropertyRegistry>,
    cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    viewport: elidex_plugin::Size,
    device_facts: crate::ipc::DeviceFacts,
    activation: crate::DocumentActivation,
) -> crate::PipelineResult {
    crate::build_pipeline_interactive_shared(
        "",
        None,
        font_db,
        network_handle,
        registry,
        cookie_jar,
        // Nothing else has this origin, so there is no stored data to share.
        None,
        viewport,
        device_facts,
        activation,
        Some(crate::PreEvalFrameState {
            origin: SecurityOrigin::opaque(),
            sandbox_flags: navigable.sandbox_flags,
            iframe_depth: navigable.iframe_depth,
            credentialless: navigable.credentialless,
            referrer: navigable.referrer,
        }),
    )
}
