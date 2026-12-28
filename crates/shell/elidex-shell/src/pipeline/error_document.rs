//! The error document: what a navigable shows when its navigation has no document to
//! load (HTML §7.4.5 *attempt to populate the history entry's document*, step 5.4).

use std::rc::Rc;
use std::sync::Arc;

use elidex_navigation::LoadError;
use elidex_plugin::{SandboxingFlagSet, SecurityOrigin};

/// Why a navigation has no document to load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadFailure {
    /// The frame thread could not start its document.
    FrameStart,
    /// The network gave no response.
    NoResponse,
    /// elidex loads no documents with the scheme of the URL.
    UnsupportedScheme,
    /// The response may not be shown in its frame.
    FramingRefused,
    /// The frame is deeper than `MAX_IFRAME_DEPTH`.
    NestedTooDeep,
}

impl From<&LoadError> for LoadFailure {
    fn from(error: &LoadError) -> Self {
        match error {
            LoadError::FramingRefused(_) => Self::FramingRefused,
            LoadError::UnsupportedScheme(_) => Self::UnsupportedScheme,
            LoadError::Network(_) | LoadError::InvalidUrl(_) => Self::NoResponse,
        }
    }
}

impl LoadFailure {
    /// The sentence of the error document. HTML §7.4.5 step 5.4.1 asks for content that
    /// "should indicate to the user the sort of error that occurred"; the words are
    /// elidex's own.
    fn sentence(self, host: Option<&str>) -> String {
        let of_host = host.map(|host| format!(" of {host}")).unwrap_or_default();
        match self {
            Self::FrameStart => "The frame could not start its document.".into(),
            Self::NoResponse => {
                format!("The page{of_host} could not be loaded: there was no answer.")
            }
            Self::UnsupportedScheme => {
                format!(
                    "The page{of_host} could not be loaded: this kind of address is not supported."
                )
            }
            Self::FramingRefused => {
                format!("The page{of_host} does not allow other pages to show it in a frame.")
            }
            Self::NestedTooDeep => {
                format!("The page{of_host} was not loaded: too many frames are inside each other.")
            }
        }
    }
}

/// The facts of a navigable that its error document takes. They outlive the document.
pub(crate) struct NavigableFacts {
    pub sandbox_flags: SandboxingFlagSet,
    pub credentialless: bool,
    pub iframe_depth: usize,
    pub referrer: Option<url::Url>,
    pub top_level_creation_url: Option<url::Url>,
}

impl NavigableFacts {
    /// The facts of a top-level navigable.
    pub(crate) fn top_level() -> Self {
        Self {
            sandbox_flags: SandboxingFlagSet::unsandboxed(),
            credentialless: false,
            iframe_depth: 0,
            referrer: None,
            top_level_creation_url: None,
        }
    }
}

/// Build the error document of `navigable`. Every error document is made here.
///
/// Its body is one text node that names the kind of `failure` and `host`, the host of
/// the URL that was navigated to. It has the marker of
/// [`EcsDom::is_error_document`](elidex_ecs::EcsDom::is_error_document), a new opaque
/// origin (HTML §7.5.7 step 1) and no URL.
#[allow(clippy::too_many_arguments)] // The build inputs of `build_pipeline_interactive_shared`.
pub(crate) fn error_document(
    navigable: NavigableFacts,
    failure: LoadFailure,
    host: Option<&str>,
    font_db: Arc<elidex_text::FontDatabase>,
    network_handle: Rc<elidex_net::broker::NetworkHandle>,
    registry: Arc<elidex_plugin::CssPropertyRegistry>,
    cookie_jar: Option<Arc<elidex_net::CookieJar>>,
    viewport: elidex_plugin::Size,
    device_facts: crate::ipc::DeviceFacts,
    activation: crate::DocumentActivation,
) -> crate::PipelineResult {
    let mut pipeline = crate::build_pipeline_interactive_shared(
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
        // The first layout has to see the text, which is not there yet.
        activation.after_publication(),
        Some(crate::PreEvalFrameState {
            origin: SecurityOrigin::opaque(),
            sandbox_flags: navigable.sandbox_flags,
            iframe_depth: navigable.iframe_depth,
            credentialless: navigable.credentialless,
            referrer: navigable.referrer,
            about_base_url: None,
            top_level_creation_url: navigable.top_level_creation_url,
            srcdoc_referrer_source: None,
        }),
    );
    // A text node, not HTML: the host is shown as it is.
    pipeline
        .dom
        .make_error_document(pipeline.document, failure.sentence(host));
    if !activation.defer_until_registered {
        pipeline.run_initial_scripts();
    }
    pipeline
}

impl crate::PipelineResult {
    /// Whether the document is an [`error_document`].
    pub(crate) fn is_error_document(&self) -> bool {
        self.dom.is_error_document(self.document)
    }
}

/// The text of an error document. Fails if `pipeline` shows any other document, or if
/// its body is not one text node.
#[cfg(test)]
#[track_caller]
pub(crate) fn error_text(pipeline: &crate::PipelineResult) -> String {
    use elidex_script_session::HostDriver as _;

    let dom = &pipeline.dom;
    assert!(pipeline.is_error_document(), "not an error document");
    assert_eq!(pipeline.url, None);
    let origin = pipeline.runtime.origin();
    assert!(matches!(origin, SecurityOrigin::Opaque(_)), "{origin:?}");
    let body = dom.query_by_tag("body")[0];
    let children: Vec<_> = dom.children_iter(body).collect();
    let [text] = children[..] else {
        panic!("the body has {} children", children.len());
    };
    let text = dom
        .world()
        .get::<&elidex_ecs::TextContent>(text)
        .expect("a text node");
    text.0.as_scalar().expect("no lone surrogate").to_owned()
}
