//! How often a Document had a change that only a selector sees.

use hecs::Entity;

use super::EcsDom;

/// On a Document: the count of [`EcsDom::selector_state_changed`]. A missing one
/// is 0.
struct SelectorStateVersion(u64);

impl EcsDom {
    /// A state of `node` that a selector reads has changed, and it is no
    /// attribute, no link of the tree and no [`ElementState`](crate::ElementState).
    /// A kept style pass of its node document is stale then.
    pub fn selector_state_changed(&mut self, node: Entity) {
        let Some(document) = self.node_document(node) else {
            return;
        };
        let next = self.selector_state_version(document).wrapping_add(1);
        let _ = self.world.insert_one(document, SelectorStateVersion(next));
    }

    /// The number that [`Self::selector_state_changed`] moves for `document`.
    #[must_use]
    pub fn selector_state_version(&self, document: Entity) -> u64 {
        self.world
            .get::<&SelectorStateVersion>(document)
            .map_or(0, |version| version.0)
    }
}
