//! Document readiness (HTML §3.1.5) and completion (HTML §7.5.8, §13.2.7).

use hecs::Entity;

use super::EcsDom;

/// Document ready state (WHATWG HTML §3.1.5).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ReadyState {
    /// The document is still loading.
    Loading,
    /// The document has been parsed; sub-resources still loading.
    Interactive,
    /// The document and all sub-resources have finished loading.
    Complete,
}

impl ReadyState {
    /// Returns the string representation per WHATWG HTML spec.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Interactive => "interactive",
            Self::Complete => "complete",
        }
    }
}

/// The current step of a document's loading algorithm. Ordinary new
/// documents and clones have no loading component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentLoading {
    /// An inert document parsed without a browsing context.
    Inert,
    /// Waiting for registration before running any scripts.
    Building,
    /// Consuming the ordinary parser script list.
    Parsing,
    /// Parsing ended, running deferred scripts.
    Deferred,
    /// DOMContentLoaded queued, waiting for load blockers.
    Waiting,
    /// Load queued. Later requests cannot undo this decision.
    LoadQueued,
    /// Dispatching readystatechange and load.
    Notifying,
    /// Dispatching the initial pageshow.
    Showing,
    /// Completely loaded time is non-null.
    Finished,
}

impl EcsDom {
    /// Advance only once per step. A repeated or out-of-order request
    /// cannot authorize another event, even during a listener callback.
    #[must_use]
    pub fn advance_document_loading(&mut self, document: Entity, next: DocumentLoading) -> bool {
        use DocumentLoading::{
            Building, Deferred, Finished, Inert, LoadQueued, Notifying, Parsing, Showing, Waiting,
        };
        if !matches!(self.node_kind(document), Some(crate::NodeKind::Document)) {
            return false;
        }
        if !matches!(
            (self.document_loading(document), next),
            (None, Inert | Building)
                | (Some(Building), Parsing)
                | (Some(Parsing), Deferred)
                | (Some(Deferred), Waiting)
                | (Some(Waiting), LoadQueued)
                | (Some(LoadQueued), Notifying)
                | (Some(Notifying), Showing)
                | (Some(Showing), Finished)
        ) {
            return false;
        }
        self.world.insert_one(document, next).is_ok()
    }

    /// Set up an already loaded document in a navigation test.
    #[cfg(feature = "fixtures")]
    pub fn finish_loading_fixture(&mut self, document: Entity) {
        use DocumentLoading::{
            Building, Deferred, Finished, LoadQueued, Notifying, Parsing, Showing, Waiting,
        };
        for step in [
            Building, Parsing, Deferred, Waiting, LoadQueued, Notifying, Showing, Finished,
        ] {
            assert!(self.advance_document_loading(document, step));
        }
    }

    /// The document's current loading step, if any.
    #[must_use]
    pub fn document_loading(&self, document: Entity) -> Option<DocumentLoading> {
        self.world
            .get::<&DocumentLoading>(document)
            .ok()
            .map(|step| *step)
    }

    /// HTML §3.1.5. Readiness is complete before load listeners run.
    #[must_use]
    pub fn document_ready_state(&self, document: Entity) -> ReadyState {
        use DocumentLoading::{
            Building, Deferred, Finished, Inert, LoadQueued, Notifying, Parsing, Showing, Waiting,
        };
        match self.document_loading(document) {
            Some(Building | Parsing) => ReadyState::Loading,
            Some(Inert | Deferred | Waiting | LoadQueued) => ReadyState::Interactive,
            Some(Notifying | Showing | Finished) | None => ReadyState::Complete,
        }
    }

    /// Whether the document has completely finished loading (HTML §7.5.8).
    #[must_use]
    pub fn is_completely_loaded(&self, document: Entity) -> bool {
        self.document_loading(document) == Some(DocumentLoading::Finished)
    }
}

#[cfg(test)]
mod tests {
    use super::{DocumentLoading::*, EcsDom};

    #[test]
    fn readiness_changes_before_completion_and_never_rewinds() {
        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        assert_eq!(dom.document_ready_state(doc).as_str(), "complete");
        assert!(!dom.is_completely_loaded(doc));
        assert!(!dom.advance_document_loading(doc, Finished));
        for (step, expected) in [
            (Building, "loading"),
            (Parsing, "loading"),
            (Deferred, "interactive"),
            (Waiting, "interactive"),
            (LoadQueued, "interactive"),
            (Notifying, "complete"),
            (Showing, "complete"),
            (Finished, "complete"),
        ] {
            assert!(dom.advance_document_loading(doc, step));
            assert!(!dom.advance_document_loading(doc, step));
            assert!(!dom.advance_document_loading(doc, Building));
            assert_eq!(dom.document_ready_state(doc).as_str(), expected);
            assert_eq!(dom.is_completely_loaded(doc), step == Finished);
        }
    }
}
