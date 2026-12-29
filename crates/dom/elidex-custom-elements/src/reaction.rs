//! Custom element reactions and the elements that have some (WHATWG HTML
//! §4.13.7).
//!
//! An element's reactions live in its [`CustomElementState`]. The
//! [`ElementQueues`] hold the elements whose reactions are still to be run.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::DomString;

use crate::registry::{CustomElementRegistry, LifecycleCallback};
use crate::state::CustomElementState;

/// A custom element lifecycle reaction, queued on its element.
#[derive(Clone, Debug)]
pub enum CustomElementReaction {
    /// Element was inserted into a connected tree (`connectedCallback`).
    Connected(Entity),
    /// Element was removed from a connected tree (`disconnectedCallback`).
    Disconnected(Entity),
    /// Element was moved between documents (`adoptedCallback`).
    Adopted {
        entity: Entity,
        old_document: Entity,
        new_document: Entity,
    },
    /// An observed attribute was changed (`attributeChangedCallback`).
    AttributeChanged {
        entity: Entity,
        name: DomString,
        old_value: Option<DomString>,
        new_value: Option<DomString>,
    },
    /// Element should be upgraded (constructor invocation).
    Upgrade(Entity),
}

impl CustomElementReaction {
    /// Return the [`Entity`] this reaction targets regardless of
    /// variant shape (tuple-variant vs struct-variant).
    /// [`enqueue_reaction`] queues the reaction on it.
    #[must_use]
    pub fn target_entity(&self) -> Entity {
        match self {
            Self::Upgrade(e) | Self::Connected(e) | Self::Disconnected(e) => *e,
            Self::AttributeChanged { entity, .. } | Self::Adopted { entity, .. } => *entity,
        }
    }

    /// The lifecycle callback that this reaction runs; `None` for an upgrade.
    #[must_use]
    pub fn callback(&self) -> Option<LifecycleCallback> {
        match self {
            Self::Upgrade(_) => None,
            Self::Connected(_) => Some(LifecycleCallback::Connected),
            Self::Disconnected(_) => Some(LifecycleCallback::Disconnected),
            Self::Adopted { .. } => Some(LifecycleCallback::Adopted),
            Self::AttributeChanged { .. } => Some(LifecycleCallback::AttributeChanged),
        }
    }
}

/// The stack of element queues (HTML §4.13.7), kept as one list of elements.
///
/// A caller that runs its own element queue reads [`Self::length`] when it
/// starts. The elements above that mark are its queue; the elements below
/// every mark wait for the checkpoint. Operations without a reaction scope
/// transfer their elements to the separately scheduled backup queue. An element is listed once for each
/// reaction queued on it, so it can be listed after its reactions have run.
#[derive(Debug, Default)]
pub struct ElementQueues {
    elements: Mutex<Vec<(u64, Entity)>>,
    sequence: Arc<AtomicU64>,
    /// `elements.len()`, readable without the lock.
    length: AtomicUsize,
    backup: Mutex<Backup>,
}

#[derive(Debug, Default)]
struct Backup {
    elements: Vec<Entity>,
    processing: bool,
}

impl ElementQueues {
    /// Shared with the document's insertion consumer. The VM alone advances
    /// this sequence, so a native without writes needs just one read per end.
    #[must_use]
    pub fn sequence(&self) -> &Arc<AtomicU64> {
        &self.sequence
    }

    /// Number of entries still pending from before a native began.
    #[must_use]
    pub fn boundary(&self, mark: u64) -> usize {
        if self.length() == 0 {
            return 0;
        }
        self.lock().partition_point(|(stamp, _)| *stamp < mark)
    }

    /// Add `element` to the innermost element queue.
    pub fn add(&self, element: Entity) {
        let mut elements = self.lock();
        elements.push((self.sequence.fetch_add(1, Ordering::Relaxed), element));
        self.length.store(elements.len(), Ordering::Relaxed);
    }

    /// The number of elements in all queues.
    #[must_use]
    pub fn length(&self) -> usize {
        self.length.load(Ordering::Relaxed)
    }

    /// Remove and return the elements above `mark`, oldest first.
    #[must_use]
    pub fn take_above(&self, mark: usize) -> Vec<Entity> {
        let mut elements = self.lock();
        let start = mark.min(elements.len());
        let taken = elements
            .drain(start..)
            .map(|(_, element)| element)
            .collect();
        self.length.store(elements.len(), Ordering::Relaxed);
        taken
    }

    /// HTML §4.13.7, enqueue an element on the appropriate element queue,
    /// step 2. Returns true if the caller must queue the backup microtask.
    #[must_use]
    pub fn defer_above(&self, mark: usize) -> bool {
        if self.length() <= mark {
            return false;
        }
        let elements = self.take_above(mark);
        let mut backup = self.backup.lock().unwrap_or_else(PoisonError::into_inner);
        backup.elements.extend(elements);
        !std::mem::replace(&mut backup.processing, true)
    }

    /// Take the next batch. A callback may add another batch before the
    /// microtask finishes, so only clear the flag on an empty read.
    #[must_use]
    pub fn take_backup(&self) -> Vec<Entity> {
        let mut backup = self.backup.lock().unwrap_or_else(PoisonError::into_inner);
        if backup.elements.is_empty() {
            backup.processing = false;
        }
        std::mem::take(&mut backup.elements)
    }

    /// Whether a backup microtask is queued or running.
    #[must_use]
    pub fn processing_backup(&self) -> bool {
        self.backup
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .processing
    }

    /// The list is whole after every operation, so a poisoned lock is usable.
    fn lock(&self) -> MutexGuard<'_, Vec<(u64, Entity)>> {
        self.elements.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Queue `reaction` on its element and add the element to the innermost element
/// queue (HTML §4.13.7 "enqueue an element on the appropriate element queue").
/// An entity without a [`CustomElementState`] has no reactions. Nothing is
/// queued for a callback that the element's definition does not have ("enqueue
/// a custom element callback reaction" step 4), so such a change does not give
/// the element a place among the others.
pub fn enqueue_reaction(
    dom: &EcsDom,
    queues: &ElementQueues,
    registry: &CustomElementRegistry,
    reaction: CustomElementReaction,
) {
    let entity = reaction.target_entity();
    let Ok(mut state) = dom.world().get::<&mut CustomElementState>(entity) else {
        return;
    };
    if let Some(callback) = reaction.callback() {
        let definition = state.registry_key().and_then(|key| registry.get(key));
        if !definition.is_some_and(|d| d.has_callback(callback)) {
            return;
        }
    }
    state.reactions.push_back(reaction);
    queues.add(entity);
}

/// Remove and return the oldest reaction of `entity`. `None` when it has none
/// or no longer exists.
#[must_use]
pub fn take_next_reaction(dom: &EcsDom, entity: Entity) -> Option<CustomElementReaction> {
    dom.world()
        .get::<&mut CustomElementState>(entity)
        .ok()?
        .reactions
        .pop_front()
}

/// Empty `queues` and drop the reactions of every element on them.
pub fn discard_reactions(dom: &EcsDom, queues: &ElementQueues) {
    let backup = std::mem::take(&mut *queues.backup.lock().unwrap_or_else(PoisonError::into_inner));
    for entity in queues.take_above(0).into_iter().chain(backup.elements) {
        if let Ok(mut state) = dom.world().get::<&mut CustomElementState>(entity) {
            state.reactions.clear();
        }
    }
}
