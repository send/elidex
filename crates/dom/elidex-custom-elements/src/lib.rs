//! Custom Elements v1 (WHATWG HTML §4.13).
//!
//! Provides the `CustomElementRegistry` for defining custom elements,
//! the `CustomElementReaction`s queued on each element, the
//! `ElementQueues` of the elements that have some,
//! and `CustomElementState` for tracking per-element upgrade status.

mod construction_stack;
mod consumer;
mod created_element;
mod entity_spawn;
mod reaction;
mod registry;
mod state;
mod upgrade;
mod validation;

pub use construction_stack::ConstructionStackEntry;
pub use consumer::{
    classify_attribute_change, classify_connected_subtree, classify_disconnected_subtree,
    CustomElementReactionConsumer,
};
pub use created_element::{derive_created_element_components, CreatedElementComponents};
pub use elidex_ecs::is_valid_custom_element_name;
pub use entity_spawn::spawn_custom_element_entity;
pub use reaction::{
    discard_reactions, enqueue_reaction, take_next_reaction, CustomElementReaction, ElementQueues,
};
pub use registry::{
    collect_upgrade_candidates, CustomElementDefinition, CustomElementRegistry, DefineError,
    LifecycleCallback,
};
pub use state::{CEState, CustomElementState, RegistryAssociation};
pub use upgrade::{
    begin_upgrade, finalize_failure, finalize_success, prepare_upgrade,
    sync_autonomous_definition_matches, UpgradeResolution,
};
pub use validation::is_accepted_custom_element_name;

#[cfg(test)]
mod tests;
