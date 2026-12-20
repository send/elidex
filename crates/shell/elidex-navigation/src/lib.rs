//! URL navigation, document loading, and page lifecycle for elidex.
//!
//! This crate provides:
//! - [`NavigationController`] — session history management (back/forward/go).
//! - [`TraversalQueue`] / [`DrainCoordinator`] — the session-history
//!   task-boundary phase-separation substrate (deferred traversal queue + shared
//!   drain-coordinator; `docs/plans/2026-07-session-history-task-queue-model.md`).
//! - [`load_document`] — fetch a URL, parse HTML, extract and fetch sub-resources.
//! - Resource extraction helpers for `<style>`, `<link>`, and `<img>` elements.
//! - [`prepare_inline_scripts`] — the scripts of a document built without a network.

pub mod loader;
pub mod navigation;
pub mod resource;
pub mod traversal_queue;

pub use loader::{
    load_document, prepare_inline_scripts, LoadError, LoadedDocument, ResolvedScript,
};
pub use navigation::{
    classify_navigation, HistoryEntry, NavClass, NavigationController, TraversalKind,
};
pub use resource::{ImageSource, StyleSource};
pub use traversal_queue::{
    DrainCoordinator, DrainHost, DrainOutcome, PendingHistoryStep, PendingTraversal,
    TraversalDelta, TraversalQueue, UserInvolvement,
};
