//! How far a Document is on its way out (HTML §7.5.9 *Unloading documents*, §7.5.10
//! *Destroying documents*).

use hecs::Entity;

use super::EcsDom;

/// The Document's unload counter is greater than 0 (HTML §7.4.2.4 *steps to fire
/// beforeunload* step 2, §7.5.9 *unload* a Document step 8).
struct Unloading;

/// The Document has been destroyed (HTML §7.5.10 *destroy a document*).
struct Destroyed;

impl EcsDom {
    /// Set or clear that `document` runs its `beforeunload` or `unload` event. The
    /// counter of HTML never passes 1 here: no message is handled, and no script of
    /// another document runs, inside a listener.
    ///
    /// # Panics
    ///
    /// Panics if `document` is not alive.
    pub fn set_unloading(&mut self, document: Entity, unloading: bool) {
        debug_assert!(self.is_document_root(document));
        if unloading {
            debug_assert!(!self.is_unloading(document));
            self.world
                .insert_one(document, Unloading)
                .expect("live document");
        } else {
            let _ = self.world.remove_one::<Unloading>(document);
        }
    }

    /// Whether `document` runs its `beforeunload` or `unload` event.
    #[must_use]
    pub fn is_unloading(&self, document: Entity) -> bool {
        self.world.satisfies::<&Unloading>(document)
    }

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
