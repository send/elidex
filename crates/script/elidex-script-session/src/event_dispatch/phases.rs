//! DOM §2.9 dispatch, invoke and inner invoke, shared by UA and script events.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::EventPhase;

use super::{DispatchEvent, EventPathItem, FinalTargets, ListenerPlanEntry, NodeDispatchDriver};
use crate::engine::{ScriptContext, ScriptEngine};
use crate::{EventListeners, ListenerId, ScriptFailure};

/// One callback at a time. No listener-list borrow may span a call.
pub trait ListenerDriver {
    /// Listener home and receiver, valid for one invocation target.
    type Target: Copy;
    /// Engine-specific handle valid until the next call.
    type Callable;

    /// Read the live stopImmediatePropagation flag.
    fn immediate_stopped(&self) -> bool;
    /// Remove the registration, keeping its callback alive. `false` if it was
    /// not there; whoever removed it has pruned it.
    fn remove_once(&mut self, target: Self::Target, id: ListenerId) -> bool;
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
    /// Call with the current target as receiver, including the microtask
    /// checkpoint of the callback's cleanup, and then report an exception.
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
    /// Copy the state of the engine's event, as the listener left it, to a
    /// separate dispatch record if needed.
    fn sync_event(&mut self) {}
}

/// The event state exposed at one path item.
pub trait PhaseDriver<T>: ListenerDriver {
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
            // One that is no longer there has its removed field true (step 2).
            if entry.once && !driver.remove_once(target, entry.id) {
                continue;
            }
            let callable = match driver.resolve(target, entry) {
                Ok(Some(callable)) => callable,
                Ok(None) => continue,
                Err(ScriptFailure) => {
                    threw = true;
                    continue;
                }
            };
            // Steps 2.13–14: clean up, report and continue.
            driver.set_passive(entry.passive);
            threw |= driver.call(target, entry, callable).is_err();
            driver.set_passive(false);
            driver.sync_event();
            if entry.once {
                driver.prune(entry.id);
            }
        }
        driver.leave();
    }
    threw
}

pub(super) struct ShellDriver<'a, 'ctx, E> {
    pub engine: &'a mut E,
    pub event: &'a mut DispatchEvent,
    pub ctx: &'a mut ScriptContext<'ctx>,
}

impl<E: ScriptEngine> NodeDispatchDriver for ShellDriver<'_, '_, E> {
    /// The single derivation chain (`#11-bound-safe-dispatch-dom-aliasing`): a bound
    /// engine holds a raw `*mut EcsDom`, which a new reborrow of `ctx.dom` would
    /// invalidate under Stacked Borrows. So `ctx.dom` is for an unbound engine only.
    fn dom_and_event(&mut self) -> (&mut EcsDom, &mut DispatchEvent) {
        let dom = match self.engine.bound_dom_mut() {
            Some(dom) => dom,
            None => &mut *self.ctx.dom,
        };
        (dom, &mut *self.event)
    }

    fn finish(&mut self, targets: Option<FinalTargets>) {
        self.engine.finish_event_dispatch(targets);
    }
}

impl<E: ScriptEngine> PhaseDriver<EventPathItem> for ShellDriver<'_, '_, E> {
    fn halted(&self) -> bool {
        self.event.flags.propagation_stopped || self.immediate_stopped()
    }

    fn at_target(item: EventPathItem, _: bool) -> bool {
        item.at_target
    }

    fn snapshot(&mut self, item: EventPathItem, capture: bool) -> Vec<ListenerPlanEntry> {
        let (dom, event) = self.dom_and_event();
        dom.world()
            .get::<&EventListeners>(item.invocation)
            .ok()
            .map(|list| list.snapshot_listeners(&event.event_type, capture))
            .unwrap_or_default()
    }

    fn enter(&mut self, item: EventPathItem, phase: EventPhase) -> Entity {
        item.apply(self.event);
        self.event.phase = phase;
        item.invocation
    }
}

impl<E: ScriptEngine> ListenerDriver for ShellDriver<'_, '_, E> {
    type Target = Entity;
    type Callable = ();

    fn immediate_stopped(&self) -> bool {
        self.event.flags.immediate_propagation_stopped
    }

    fn remove_once(&mut self, target: Entity, id: ListenerId) -> bool {
        let (dom, _) = self.dom_and_event();
        dom.world_mut()
            .get::<&mut EventListeners>(target)
            .is_ok_and(|mut listeners| listeners.remove(id))
    }

    fn resolve(&mut self, _: Entity, _: &ListenerPlanEntry) -> Result<Option<()>, ScriptFailure> {
        // ScriptEngine resolves inside call_listener, so `sync_event` runs even on a miss.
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

    fn sync_event(&mut self) {
        self.engine.finish_event_listener(self.event);
    }
}
