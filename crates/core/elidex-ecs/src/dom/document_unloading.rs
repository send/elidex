//! How far a Document is on its way out (HTML §7.5.9 *Unloading documents*, §7.5.10
//! *Destroying documents*).

use hecs::Entity;

use super::EcsDom;

/// The Document has been destroyed (HTML §7.5.10 *destroy a document*).
struct Destroyed;

impl EcsDom {
    /// Record that `document` is destroyed (HTML §7.5.10).
    ///
    /// # Panics
    ///
    /// Panics if `document` is not alive.
    pub fn mark_destroyed(&mut self, document: Entity) {
        debug_assert!(self.is_document_root(document));
        self.world
            .insert_one(document, Destroyed)
            .expect("live document");
    }

    /// Whether `document` is destroyed (HTML §7.5.10).
    #[must_use]
    pub fn is_destroyed(&self, document: Entity) -> bool {
        self.world.satisfies::<&Destroyed>(document)
    }
}
