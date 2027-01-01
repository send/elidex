//! The node walk over a driver that writes down each step.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::EventPhase;

use super::phases::{run_phases, ListenerDriver, PhaseDriver, ShellDriver};
use super::test_support::{elem, RecordingEngine};
use super::{build_propagation_path, DispatchEvent, EventPathItem, ListenerPlanEntry};
use crate::engine::ScriptContext;
use crate::{EventListeners, ListenerId, ScriptFailure, SessionCore};

#[derive(Debug, PartialEq)]
enum Step {
    Enter(Entity, EventPhase),
    Resolve(ListenerId),
    Call(ListenerId),
    Prune(ListenerId),
}

/// What a listener does, given the DOM, the record and its own ID.
type Listener<'a> = dyn FnMut(&mut EcsDom, &mut DispatchEvent, ListenerId) + 'a;

struct Stub<'a> {
    dom: EcsDom,
    event: DispatchEvent,
    log: Vec<Step>,
    listener: &'a mut Listener<'a>,
}

fn remove(dom: &EcsDom, target: Entity, id: ListenerId) -> bool {
    dom.world()
        .get::<&mut EventListeners>(target)
        .is_ok_and(|mut listeners| listeners.remove(id))
}

impl ListenerDriver for Stub<'_> {
    type Target = Entity;
    type Callable = ();

    fn immediate_stopped(&self) -> bool {
        self.event.flags.immediate_propagation_stopped
    }

    fn remove_once(&mut self, target: Entity, id: ListenerId) -> bool {
        remove(&self.dom, target, id)
    }

    fn resolve(
        &mut self,
        _: Entity,
        entry: &ListenerPlanEntry,
    ) -> Result<Option<()>, ScriptFailure> {
        self.log.push(Step::Resolve(entry.id));
        Ok(Some(()))
    }

    fn call(&mut self, _: Entity, entry: &ListenerPlanEntry, (): ()) -> Result<(), ScriptFailure> {
        self.log.push(Step::Call(entry.id));
        (self.listener)(&mut self.dom, &mut self.event, entry.id);
        Ok(())
    }

    fn prune(&mut self, id: ListenerId) {
        self.log.push(Step::Prune(id));
    }
}

impl PhaseDriver<EventPathItem> for Stub<'_> {
    fn halted(&self) -> bool {
        self.event.flags.propagation_stopped || self.immediate_stopped()
    }

    fn at_target(item: EventPathItem, _: bool) -> bool {
        item.at_target
    }

    fn snapshot(&mut self, item: EventPathItem, capture: bool) -> Vec<ListenerPlanEntry> {
        self.dom
            .world()
            .get::<&EventListeners>(item.invocation)
            .map(|list| list.snapshot_listeners(&self.event.event_type, capture))
            .unwrap_or_default()
    }

    fn enter(&mut self, item: EventPathItem, phase: EventPhase) -> Entity {
        item.apply(&mut self.event);
        self.event.phase = phase;
        self.log.push(Step::Enter(item.invocation, phase));
        item.invocation
    }
}

/// Registers bubble listeners for `x` at `target`, one for each `once`.
fn listen<const N: usize>(dom: &mut EcsDom, target: Entity, once: [bool; N]) -> [ListenerId; N] {
    let mut listeners = EventListeners::new();
    let ids = once.map(|once| listeners.add_with_options("x", false, once, false));
    dom.world_mut().insert_one(target, listeners).unwrap();
    ids
}

/// DOM §2.9 inner invoke step 2: only listeners whose removed is false.
#[test]
fn a_once_registration_that_an_earlier_listener_removed_is_not_looked_up() {
    let mut dom = EcsDom::new();
    let target = elem(&mut dom, "div");
    let [first, gone, last] = listen(&mut dom, target, [false, true, true]);
    let event = DispatchEvent::new("x", target);
    let path = build_propagation_path(&dom, &event, None, None);
    let mut listener = |dom: &mut EcsDom, _: &mut DispatchEvent, id: ListenerId| {
        if id == first {
            assert!(remove(dom, target, gone), "it is registered until now");
        }
    };
    let mut stub = Stub {
        dom,
        event,
        log: Vec::new(),
        listener: &mut listener,
    };
    run_phases(&mut stub, &path, true);
    assert_eq!(
        stub.log,
        [
            Step::Enter(target, EventPhase::AtTarget),
            Step::Resolve(first),
            Step::Call(first),
            Step::Resolve(last),
            Step::Call(last),
            Step::Prune(last),
        ]
    );
}

#[test]
fn the_shell_driver_tells_whether_the_registration_was_there() {
    let mut dom = EcsDom::new();
    let mut session = SessionCore::new();
    let target = elem(&mut dom, "div");
    let [id] = listen(&mut dom, target, [true]);
    let mut event = DispatchEvent::new("x", target);
    let mut driver = ShellDriver {
        engine: &mut RecordingEngine::default(),
        event: &mut event,
        ctx: &mut ScriptContext::new(&mut session, &mut dom, target),
    };
    assert!(driver.remove_once(target, id));
    assert!(!driver.remove_once(target, id));
}
