//! Custom element reaction queue (WHATWG HTML §4.13.7).
//!
//! Reactions are batched and processed at specific checkpoints
//! (after script execution, event dispatch, and DOM mutation flush).

use std::collections::VecDeque;

use elidex_ecs::Entity;
use elidex_plugin::DomString;

/// A custom element lifecycle reaction to be processed at the next checkpoint.
///
/// The runtime drains this queue at engine checkpoints. HTML §4.13.7
/// specifies per-element queues (`#11-ce-element-queue-grouping`).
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
    /// variant shape (tuple-variant vs struct-variant). Used by
    /// [`scrub_entity_reactions`] for queue retention.
    #[must_use]
    pub fn target_entity(&self) -> Entity {
        match self {
            Self::Upgrade(e) | Self::Connected(e) | Self::Disconnected(e) => *e,
            Self::AttributeChanged { entity, .. } | Self::Adopted { entity, .. } => *entity,
        }
    }
}

/// Drop every queued reaction that targets `entity` from `queue`.
/// HTML §4.13.5 step 11, exception cleanup step 2, empties the element's
/// reaction queue. Here its reactions share a queue with other elements.
pub fn scrub_entity_reactions(queue: &mut VecDeque<CustomElementReaction>, entity: Entity) {
    queue.retain(|r| r.target_entity() != entity);
}
