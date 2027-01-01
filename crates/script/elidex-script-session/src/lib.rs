//! Script session abstraction bridging JS engines and the ECS DOM.
//!
//! This crate provides the unified boundary between script engines
//! (`SpiderMonkey`, V8, etc.) and the elidex ECS-based DOM. It includes:
//!
//! - **`SessionCore`** — Mutation buffer and identity mapping coordinator
//! - **`IdentityMap`** — Bidirectional mapping between ECS entities and JS object references
//! - **`Mutation`** — Buffered DOM mutation operations applied on flush
//! - **`DomApiHandler`** / **`CssomApiHandler`** — Traits for DOM/CSSOM method dispatch

#[macro_use]
mod macros;
mod cssom_api;
mod dom_api;
mod engine;
pub mod event_dispatch;
pub mod event_handler_consumer;
mod event_handler_processing;
pub mod event_handler_reconcile;
pub mod event_listener;
pub mod event_queue;
mod host_effects;
mod identity_map;
mod mutation;
mod navigation;
mod outbound;
mod outcome;
pub mod scripting;
mod session;
mod types;
mod window_geometry;
mod window_message;

pub use cssom_api::CssomApiHandler;
pub use dom_api::DomApiHandler;
pub use elidex_ecs::ReadyState;
pub use engine::{EvalResult, HostDriver, ScriptContext, ScriptEngine};
pub use event_dispatch::activation::ActivationHost;
pub use event_dispatch::{
    build_propagation_path, get_the_parent, has_listener_on_path, retarget, script_dispatch_event,
    script_dispatch_event_core, DispatchEvent, DispatchFlags, ListenerPlanEntry,
};
pub use event_handler_consumer::{
    document_cookie_spec_level, event_handler_attr_event_type, event_handler_attr_spec_level,
    live_collection_spec_level, web_storage_spec_level, EventHandlerAttributeConsumer,
    HandlerRemovals, HandlerScope, DEDICATED_WORKER_EVENT_HANDLER_ATTRS, EVENT_HANDLER_ATTRS,
    WORKER_EVENT_HANDLER_ATTRS, WORKER_OBJECT_EVENT_HANDLER_ATTRS,
};
pub use event_handler_processing::{
    determine_event_handler_target, process_before_handler_write, ActiveDocument,
    HandlerAttrsProcessed, PreBindHandlerAttrsProcessed,
};
pub use event_handler_reconcile::{
    complete_event_handler_compile, reconcile_event_handler, HandlerCompiled, HandlerParameters,
    HandlerReconcile,
};
pub use event_listener::{
    EventListeners, ListenerEntry, ListenerId, ListenerKind, UncompiledHandler,
};
pub use event_queue::{EventQueue, QueuedEvent};
pub use host_effects::{IdbVersionChangeRequest, StorageChange};
pub use identity_map::IdentityMap;
pub use mutation::{
    apply_adopt_node, apply_adopt_node_checked, apply_append_child, apply_insert_adjacent_html,
    apply_insert_before, apply_insertion, apply_mutation, apply_remove_attribute,
    apply_remove_attribute_node, apply_remove_child, apply_remove_children_reversed,
    apply_replace_all, apply_replace_all_checked, apply_replace_child, apply_replace_child_checked,
    apply_replace_data, apply_set_attribute, apply_set_attribute_node, apply_set_inner_html,
    apply_set_outer_html, attribute_record, character_data_record, convert_arg_source_records,
    resolve_adjacent_site, AdjacentSite, AttributeNodeSet, Mutation, MutationKind, MutationRecord,
    OuterHtmlError, SetInnerHtmlOptions,
};
pub use navigation::{
    location_navigation_type, resolve_window_open, window_open_disposition, HistoryAction,
    HistoryStepEvents, NamedFrameNavigation, NavigationRequest, NavigationType, OpenTabRequest,
    SerializedState, WindowOpenDisposition, WindowOpenIntent,
};
pub use outbound::{
    append_request, has_outbound_requests, take_form_request, take_script_request,
    take_window_opens, FormNavigation, OutboundRequest, OutboundRequests, PostBody,
};
pub use outcome::ScriptFailure;
pub use scripting::{scripting_disabled_for_platform_object, ScriptingContext};
pub use session::{CssomSheetState, DetachedRules, DomOperationEffects, LayoutReader, SessionCore};
pub use types::{
    ComponentKind, DocumentGeneration, DomApiError, DomApiErrorKind, JsObjectRef, ScopedEntity,
};
pub use window_geometry::WindowGeometry;
pub use window_message::{DocumentTarget, NavigableId, TargetOrigin, WindowMessage, WindowRoutes};
