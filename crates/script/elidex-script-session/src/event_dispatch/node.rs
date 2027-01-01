//! DOM §2.9 *dispatch* at a node.

use elidex_ecs::EcsDom;

use super::phases::{run_phases, PhaseDriver};
use super::{
    build_propagation_path, final_targets, DispatchEvent, EventPathItem, FinalTargets,
    RelatedEndpoint,
};
use crate::ActiveDocument;

/// What *dispatch* returns (DOM §2.9 step 13).
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchOutcome {
    Canceled,
    NotCanceled,
}

impl DispatchOutcome {
    /// The outcome for the event's canceled flag.
    pub fn from_canceled_flag(canceled: bool) -> Self {
        if canceled {
            Self::Canceled
        } else {
            Self::NotCanceled
        }
    }

    pub fn is_canceled(self) -> bool {
        self == Self::Canceled
    }

    pub fn is_not_canceled(self) -> bool {
        self == Self::NotCanceled
    }
}

/// What differs between the callers of [`dispatch_node_event`]. The order of the
/// steps does not.
pub trait NodeDispatchDriver: PhaseDriver<EventPathItem> {
    /// The DOM and the record of this dispatch, for one short borrow.
    fn dom_and_event(&mut self) -> (&mut EcsDom, &mut DispatchEvent);
    /// The path is frozen and no listener has run: show the path and the target
    /// on an event object that exists.
    fn publish_path(&mut self) {}
    /// Steps 7–11 on the event object, if there is one. `None`: the path was empty.
    fn finish(&mut self, targets: Option<FinalTargets>);
}

/// Every dispatch at a node runs here. The driver sets and keeps the dispatch flag
/// of the event object (step 1). The activation behavior (steps 3, 6.4, 6.5, 6.12 and
/// 12) is missing; `docs/plans/2026-12-activation-in-dispatch.md` §6.8 adds it.
pub fn dispatch_node_event<D: NodeDispatchDriver>(
    driver: &mut D,
    active: Option<ActiveDocument>,
    related: Option<RelatedEndpoint>,
) -> DispatchOutcome {
    let (dom, event) = driver.dom_and_event();
    // Steps 2, 4 and 6.1–6.9.
    let path = build_propagation_path(dom, event, active, related);
    // Steps 5, 6.10 and 6.11.
    let targets = final_targets(dom, &path, event.bubbles);
    let (routing, bubbles) = (event.target, event.bubbles);
    if targets.is_some() {
        event.set_path(&path);
        driver.publish_path();
        // Steps 6.13 and 6.14.
        run_phases(driver, &path, bubbles);
    }
    // Steps 7–11, on the event object and then on the record.
    driver.finish(targets);
    let (_, event) = driver.dom_and_event();
    event.finish(routing, targets);
    event.outcome()
}
