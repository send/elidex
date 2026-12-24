//! DOM §2.9 dispatch, invoke and inner invoke, shared by UA and script events.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::EventPhase;

use super::{DispatchEvent, EventPathItem, ListenerPlanEntry};
use crate::engine::{ScriptContext, ScriptEngine};
use crate::{EventListeners, ListenerId, ScriptFailure};

/// Existing additional checkpoints around engine-side once cleanup.
pub enum Checkpoint {
    /// UA dispatch.
    BeforePrune,
    /// Script Node dispatch (#11-vm-ua-fire-listener-microtask-checkpoint).
    AfterPrune,
    /// VM targets rely on callback cleanup alone.
    CallbackOnly,
}

/// One callback at a time. No listener-list borrow may span a call.
pub trait ListenerDriver {
    /// Listener home and receiver, valid for one invocation target.
    type Target: Copy;
    /// Engine-specific handle valid until the next call.
    type Callable;

    /// Read the live stopImmediatePropagation flag.
    fn immediate_stopped(&self) -> bool;
    /// Remove the registration, keeping its callback alive.
    fn remove_once(&mut self, target: Self::Target, id: ListenerId);
    /// A removed listener yields None. Failures have already been reported.
    ///
    /// # Errors
    /// Returns a failure if handler compilation failed.
    fn resolve(
        &mut self,
        target: Self::Target,
        entry: &ListenerPlanEntry,
    ) -> Result<Option<Self::Callable>, ScriptFailure>;
    /// Update a reused event. UA events get the bit at construction.
    fn set_passive(&mut self, _passive: bool) {}
    /// Call with the current target as receiver.
    ///
    /// # Errors
    /// Returns a failure after reporting a listener exception.
    fn call(
        &mut self,
        target: Self::Target,
        entry: &ListenerPlanEntry,
        callable: Self::Callable,
    ) -> Result<(), ScriptFailure>;
    /// Release the engine-side callback and signal link.
    fn prune(&mut self, id: ListenerId);
    /// Perform an explicit microtask checkpoint.
    fn checkpoint(&mut self);
}

/// The event state exposed at one path item.
pub trait PhaseDriver<T>: ListenerDriver {
    /// Preserve each entry point's checkpoint timing during consolidation.
    const CHECKPOINT: Checkpoint;
    /// VM objects publish currentTarget even for empty lists.
    const ENTER_EMPTY: bool = false;
    /// Either propagation stop flag ends the walk between targets.
    fn halted(&self) -> bool;
    /// True for path entries with a non-null shadow-adjusted target.
    fn at_target(item: T, last: bool) -> bool;
    /// DOM §2.9 invoke step 8. Release all borrows before entering script.
    fn snapshot(&mut self, item: T, capture: bool) -> Vec<ListenerPlanEntry>;
    /// Apply the frozen targets and phase.
    fn enter(&mut self, item: T, phase: EventPhase) -> Self::Target;
    /// Copy live flags back to a separate dispatch record if needed.
    fn leave(&mut self) {}
}

/// DOM §2.9 dispatch steps 6.13–14. Each pass invokes its own listener
/// snapshot, even for AT_TARGET. Return whether any listener threw for
/// IndexedDB §5.9/§5.10. Invoke step 11 legacy fallback: not implemented.
pub fn run_phases<T: Copy, D: PhaseDriver<T>>(driver: &mut D, path: &[T], bubbles: bool) -> bool {
    let mut threw = false;
    let capture = path.iter().enumerate().map(|item| (true, item));
    let bubble = path.iter().enumerate().rev().map(|item| (false, item));
    for (capturing, (index, &item)) in capture.chain(bubble) {
        if driver.halted() {
            break;
        }
        let phase = if D::at_target(item, index + 1 == path.len()) {
            EventPhase::AtTarget
        } else if capturing {
            EventPhase::Capturing
        } else if bubbles {
            EventPhase::Bubbling
        } else {
            continue;
        };
        let entries = driver.snapshot(item, capturing);
        if !D::ENTER_EMPTY && entries.is_empty() {
            continue;
        }
        let target = driver.enter(item, phase);
        for entry in &entries {
            if driver.immediate_stopped() {
                break;
            }
            // Inner invoke 2.5: nested dispatch must miss this registration.
            if entry.once {
                driver.remove_once(target, entry.id);
            }
            let callable = match driver.resolve(target, entry) {
                Ok(Some(callable)) => callable,
                Ok(None) => continue,
                Err(ScriptFailure) => {
                    threw = true;
                    continue;
                }
            };
            // Steps 2.13–14: report and continue, including cleanup.
            driver.set_passive(entry.passive);
            threw |= driver.call(target, entry, callable).is_err();
            driver.set_passive(false);
            if matches!(D::CHECKPOINT, Checkpoint::BeforePrune) {
                driver.checkpoint();
            }
            if entry.once {
                driver.prune(entry.id);
            }
            if matches!(D::CHECKPOINT, Checkpoint::AfterPrune) {
                driver.checkpoint();
            }
        }
        driver.leave();
    }
    threw
}

pub(super) struct ShellDriver<'a, 'ctx> {
    pub engine: &'a mut dyn ScriptEngine,
    pub event: &'a mut DispatchEvent,
    pub ctx: &'a mut ScriptContext<'ctx>,
    pub saved_target: Entity,
}

impl PhaseDriver<EventPathItem> for ShellDriver<'_, '_> {
    const CHECKPOINT: Checkpoint = Checkpoint::BeforePrune;

    fn halted(&self) -> bool {
        self.event.flags.propagation_stopped || self.immediate_stopped()
    }

    fn at_target(item: EventPathItem, _: bool) -> bool {
        item.at_target
    }

    fn snapshot(&mut self, item: EventPathItem, capture: bool) -> Vec<ListenerPlanEntry> {
        let dom = match self.engine.bound_dom_mut() {
            Some(d) => d,
            None => &mut *self.ctx.dom,
        };
        dom.world()
            .get::<&EventListeners>(item.invocation)
            .ok()
            .map(|list| list.snapshot_listeners(&self.event.event_type, capture))
            .unwrap_or_default()
    }

    fn enter(&mut self, item: EventPathItem, phase: EventPhase) -> Entity {
        item.apply(self.event, self.saved_target);
        self.event.phase = phase;
        item.invocation
    }
}

impl ListenerDriver for ShellDriver<'_, '_> {
    type Target = Entity;
    type Callable = ();

    fn immediate_stopped(&self) -> bool {
        self.event.flags.immediate_propagation_stopped
    }

    fn remove_once(&mut self, target: Entity, id: ListenerId) {
        // Bound dispatch must never reborrow ctx.dom while the VM owns it.
        let dom: &mut EcsDom = match self.engine.bound_dom_mut() {
            Some(d) => d,
            None => self.ctx.dom,
        };
        if let Ok(mut listeners) = dom.world_mut().get::<&mut EventListeners>(target) {
            listeners.remove(id);
        }
    }

    fn resolve(&mut self, _: Entity, _: &ListenerPlanEntry) -> Result<Option<()>, ScriptFailure> {
        // ScriptEngine resolves inside call_listener. Its checkpoint runs even on a miss.
        Ok(Some(()))
    }

    fn call(
        &mut self,
        target: Entity,
        entry: &ListenerPlanEntry,
        (): (),
    ) -> Result<(), ScriptFailure> {
        self.engine.call_listener(
            entry.id,
            self.event,
            target,
            entry.passive,
            entry.is_handler,
            self.ctx,
        )
    }

    fn prune(&mut self, id: ListenerId) {
        self.engine.remove_listener(id);
    }

    fn checkpoint(&mut self) {
        self.engine.run_microtasks(self.ctx);
        self.engine.sync_event_flags(self.event);
    }
}
