//! ECS-based DOM storage for elidex (Ch.12).
//!
//! Uses `hecs` to store DOM nodes as entities with component data,
//! providing a cache-friendly, archetype-based representation.

// No unsafe in this crate: the last use, a raw-pointer dispatch guard, was
// Stacked Borrows UB. This keeps unsafe from coming back; it does not check
// aliasing itself (only miri does).
#![forbid(unsafe_code)]

pub mod column;
mod components;
pub mod containing_box;
mod custom_element_name;
mod document_kind;
mod dom;
mod fragment_tree;
mod images;
mod principal_flow;
pub use principal_flow::principal_flow;
#[cfg(feature = "fixtures")]
pub use principal_flow::PRINCIPAL_SCANS;
mod script_state;
mod scroll;
mod url_environment;

pub use custom_element_name::is_valid_custom_element_name;
pub use document_kind::{DocumentContentType, DocumentKind};
pub use elidex_plugin::NavigableId;
pub use images::{
    BackgroundChanges, BackgroundOwner, BackgroundSource, ImageAttempt, ImageCompletions, ImageRef,
    ParsedImageBatch,
};

/// The placeholder `about:blank` base URL used while
/// `#11-document-base-url` slot is pending (no real
/// `DocumentUrl` ECS state yet).  Pre-parsed once on first call.
///
/// Consumers: [`EcsDom::create_document_root`] initial
/// [`DocumentBaseUrl`] + the fallback base URL in `elidex-dom-api` of a
/// Document without [`AboutBaseUrl`].
#[must_use]
pub fn about_blank_url() -> url::Url {
    static URL: std::sync::OnceLock<url::Url> = std::sync::OnceLock::new();
    URL.get_or_init(|| url::Url::parse("about:blank").expect("about:blank parses"))
        .clone()
}

/// `about:srcdoc`, the URL of an iframe `srcdoc` document (HTML §4.8.5
/// *process the iframe attributes* step 1.3).  Pre-parsed once on first call.
#[must_use]
pub fn about_srcdoc_url() -> url::Url {
    static URL: std::sync::OnceLock<url::Url> = std::sync::OnceLock::new();
    URL.get_or_init(|| url::Url::parse("about:srcdoc").expect("about:srcdoc is valid"))
        .clone()
}

pub use components::{
    AboutBaseUrl, AnonymousTableMarker, AttributeKey, Attributes, BaseFrozenUrl, ColumnFlowSlice,
    CommentData, CreatedBeforeBase, DialogReturnValue, DocTypeData, DocumentBaseUrl,
    DocumentCspList, ElementState, IframeData, ImageData, InColumn, InlineBoxStart,
    InlineBoxStarts, InlineFlow, InlineFlowLine, InlineFlowRun, InlineFragment, InlineStyle,
    IsModalDialog, LinkStylesheet, ListItemMarker, LoadingAttribute, Namespace, NodeKind,
    NonAtomicInlineBox, OutputDefaultValue, OutputValueOverride, PseudoElementMarker, ScrollRange,
    ScrollState, ShadowRoot, ShadowRootMode, SlotAssignmentMode, SrcdocReferrerSource, TextContent,
    TopLevelCreationUrl,
};
pub(crate) use components::{ShadowHost, TagType};
pub use dom::document_loading::{DocumentLoading, ReadyState};
pub use dom::equality::{
    DOCUMENT_POSITION_CONTAINED_BY, DOCUMENT_POSITION_CONTAINS, DOCUMENT_POSITION_DISCONNECTED,
    DOCUMENT_POSITION_FOLLOWING, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC,
    DOCUMENT_POSITION_PRECEDING,
};
pub use dom::shadow::{ShadowAttachError, ShadowInit, SlotAssignError};
#[cfg(any(test, feature = "fixtures"))]
pub use dom::RecordedMutation;
pub use dom::{
    layout_output_types, AdoptedContents, AttributeWrite, CloneScope, ColumnBoxOwners,
    CreationCause, DespawnCapture, DispatcherTake, EcsDom, ElementNameCounts, ElementNameQuery,
    ExpandedNameRef, FragmentInsertion, FragmentView, InlineBoxPieces, InlinePieces, LayoutOutput,
    LightTreeStep, MutationDispatcher, MutationEvent, NameUnits, NamespaceRef, NewNodeOwner,
    Placement, ScreenGeometry, SinceLayout, SlotExpansion, SlotOrigin, StructuralStop, StyleOutput,
    SummarySlots, SweepCounts, TemplateContentsWalk, WorldBinding, MAX_ANCESTOR_DEPTH,
    TRANSIENT_ACTIVATION_DURATION,
};
pub use fragment_tree::{BoxFragment, FragmentContent, FragmentId, FragmentNode, FragmentTree};
/// The shared bytes of [`ImageData`], not the `Blob` of the File API.
pub use linebender_resource_handle::Blob;
pub use script_state::{ParserScripts, ScriptLists, ScriptState};
pub use scroll::{
    commit_scroll, reconcile_scroll, scroll_offset, scroll_to, ScrollRevision, WantedScroll,
};

// Re-export hecs Entity for downstream consumers.
pub use hecs::Entity;
pub use url_environment::{DocumentEncoding, EncodingParsedUrl, UrlEnvironment};
