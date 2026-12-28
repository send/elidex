//! Identity and delivery conditions for HTML §9.3.3.
use elidex_plugin::SecurityOrigin;
use std::sync::Arc;

use crate::DocumentGeneration;

pub use elidex_plugin::NavigableId;

/// Whom a message is for. The sender fixes it when it sends; each document that
/// receives the message compares it with what the document is then.
#[derive(Clone, Debug)]
pub enum DocumentTarget {
    /// One document.
    Document {
        navigable: NavigableId,
        generation: DocumentGeneration,
        expected_origin: SecurityOrigin,
    },
    /// Every document of the origin: the *broadcast* of a storage change (HTML
    /// §12.2.1) and an IndexedDB `versionchange`.
    Origin(SecurityOrigin),
}

impl DocumentTarget {
    #[must_use]
    pub fn matches(
        &self,
        id: &NavigableId,
        current: DocumentGeneration,
        origin: &SecurityOrigin,
    ) -> bool {
        match self {
            Self::Document {
                navigable,
                generation,
                expected_origin,
            } => navigable == id && *generation == current && expected_origin == origin,
            Self::Origin(expected) => expected == origin,
        }
    }
}

/// HTML §9.3.3 steps 4–5 and 8.1. Separate from document identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetOrigin {
    Any,
    Exact(SecurityOrigin),
}

impl TargetOrigin {
    /// # Errors
    /// Invalid absolute URLs require a synchronous SyntaxError.
    pub fn resolve(value: &str, sender: &SecurityOrigin) -> Result<Self, url::ParseError> {
        match value {
            "*" => Ok(Self::Any),
            "/" => Ok(Self::Exact(sender.clone())),
            _ => Ok(Self::Exact(SecurityOrigin::from_url(&url::Url::parse(
                value,
            )?))),
        }
    }

    #[must_use]
    pub fn permits(&self, origin: &SecurityOrigin) -> bool {
        match self {
            Self::Any => true,
            Self::Exact(expected) => expected == origin,
        }
    }
}

/// A VM sends an intent. Only the shell has the receiving document's generation.
#[derive(Clone, Debug)]
pub struct WindowMessage {
    pub target: NavigableId,
    pub target_origin: TargetOrigin,
    pub origin: SecurityOrigin,
    pub data: String,
}

/// Immutable endpoints installed before a child document's initial scripts.
#[derive(Clone)]
pub struct WindowRoutes {
    pub parent: NavigableId,
    pub top: NavigableId,
    pub send: Arc<dyn Fn(WindowMessage) + Send + Sync>,
}

impl std::fmt::Debug for WindowRoutes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowRoutes").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_receiver_document_and_origin_are_separate_conditions() {
        fn assert_send<T: Send>() {}
        assert_send::<DocumentTarget>();
        assert_send::<WindowRoutes>();
        let id = NavigableId::fresh();
        let generation = DocumentGeneration::fresh();
        let origin = SecurityOrigin::opaque();
        let other = SecurityOrigin::opaque();
        let target = DocumentTarget::Document {
            navigable: id.clone(),
            generation,
            expected_origin: origin.clone(),
        };
        assert!(target.matches(&id, generation, &origin));
        assert!(!target.matches(&NavigableId::fresh(), generation, &origin));
        assert!(!target.matches(&id, DocumentGeneration::fresh(), &origin));
        assert!(!target.matches(&id, generation, &other));
        let same_origin = DocumentTarget::Origin(origin.clone());
        assert!(same_origin.matches(&NavigableId::fresh(), DocumentGeneration::fresh(), &origin));
        assert!(!same_origin.matches(&id, generation, &other));
        let slash = TargetOrigin::resolve("/", &origin).unwrap();
        assert!(slash.permits(&origin.clone()));
        assert!(!slash.permits(&other));
        assert!(TargetOrigin::resolve("*", &origin).unwrap().permits(&other));
        assert!(!TargetOrigin::resolve("data:,x", &origin)
            .unwrap()
            .permits(&origin));
        assert!(TargetOrigin::resolve("null", &origin).is_err());
        let tuple = SecurityOrigin::from_url(&url::Url::parse("https://example.com/").unwrap());
        assert!(TargetOrigin::resolve("https://example.com:443/a", &origin)
            .unwrap()
            .permits(&tuple));
    }
}
