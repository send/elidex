//! Observer API implementations (`MutationObserver`, `ResizeObserver`, `IntersectionObserver`).
//!
//! Engine-independent implementations that can be bound to any JS engine.

pub mod intersection;
pub mod mutation;
pub mod resize;

use elidex_ecs::EcsDom;

/// Whether an observer of size or intersection has a target in `dom`. Without one an
/// update has no observation to deliver.
#[must_use]
pub fn has_layout_target(dom: &EcsDom) -> bool {
    resize::any_target(dom, |_| true) || intersection::any_target(dom, |_| true)
}

/// Whether an observer of size or intersection has a target that no update has reported
/// yet. Resize Observer §3.4.5 *broadcast active resize observations* writes the last
/// reported size, and Intersection Observer §3.4.2 asks for an update for a target that
/// has no first entry. One delivery answers for every target, also for one without a box.
#[must_use]
pub fn has_unreported_target(dom: &EcsDom) -> bool {
    resize::any_target(dom, |reported| !reported)
        || intersection::any_target(dom, |reported| !reported)
}
