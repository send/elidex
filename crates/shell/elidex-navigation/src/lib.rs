//! URL navigation, document loading, and page lifecycle for elidex.
//!
//! This crate provides:
//! - [`NavigationController`] — session history management (back/forward/go).
//! - [`TraversalQueue`] / [`DrainCoordinator`] — the session-history
//!   task-boundary phase-separation substrate (deferred traversal queue + shared
//!   drain-coordinator; `docs/plans/2026-07-session-history-task-queue-model.md`).
//! - [`receive_document`], [`DocumentResponse::accept`] and [`publish_document`] — the
//!   steps of a load: fetch a URL, check its embedding, then parse the HTML and fetch
//!   its sub-resources.
//! - [`document_scheme()`] — whether a URL's scheme gives a navigation a document.
//! - Resource extraction helpers for `<style>`, `<link>`, and `<img>` elements.
//! - [`prepare_inline_scripts`] — the scripts of a document built without a network.

pub mod document_scheme;
mod image_decode;
mod image_requests;
pub use image_requests::BackgroundRequests;
pub mod loader;
pub mod navigation;
pub mod resource;
pub mod traversal_queue;

pub use document_scheme::{document_scheme, DocumentScheme};
pub use loader::{
    prepare_inline_scripts, publish_document, receive_document, receive_navigation,
    AcceptedResponse, AsyncScriptFetch, DocumentResponse, Embedding, FramingCheck, LoadError,
    LoadedDocument,
};
pub use navigation::{
    classify_navigation, history_handling, script_history_handling, HistoryEntry, NavClass,
    NavigationController, TraversalKind,
};
pub use resource::{ImageSource, StyleSource};
pub use traversal_queue::{
    DrainCoordinator, DrainHost, DrainOutcome, PendingHistoryStep, PendingTraversal,
    TraversalDelta, TraversalQueue, UserInvolvement,
};
