//! Whether a Document is completely loaded (HTML §7.5.8 *Finishing the loading
//! process*).

use hecs::Entity;

use super::EcsDom;

/// The Document's *completely loaded time* is non-null. A new Document does not have
/// it, and a clone does not copy it.
struct CompletelyLoaded;

impl EcsDom {
    /// *Completely finish loading* `document` (HTML §7.5.8), step 2.
    ///
    /// # Panics
    ///
    /// Panics if `document` is not alive.
    pub fn mark_completely_loaded(&mut self, document: Entity) {
        debug_assert!(self.is_document_root(document));
        self.world
            .insert_one(document, CompletelyLoaded)
            .expect("live document");
    }

    /// Whether `document` is *completely loaded* (HTML §7.5.8).
    #[must_use]
    pub fn is_completely_loaded(&self, document: Entity) -> bool {
        self.world.satisfies::<&CompletelyLoaded>(document)
    }
}
