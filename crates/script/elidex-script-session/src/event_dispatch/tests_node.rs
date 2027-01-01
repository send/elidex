//! The node walk over a driver that writes down each step.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::EventPhase;

use super::phases::{run_phases, ListenerDriver, PhaseDriver, ShellDriver};
use super::test_support::{elem, setup_shadow_dom, RecordingEngine};
use super::{
    build_propagation_path, dispatch_node_event, DispatchEvent, DispatchOutcome, EventPathItem,
    FinalTargets, ListenerPlanEntry, NodeDispatchDriver,
};
use crate::engine::ScriptContext;
use crate::{ActiveDocument, EventListeners, ListenerId, ScriptFailure, SessionCore};

#[derive(Debug, PartialEq)]
enum Step {
    Publish(Vec<Entity>),
    Enter(Entity, EventPhase),
    Resolve(ListenerId),
    Call(ListenerId),
    Prune(ListenerId),
    /// The final target, unless the path was empty.
    Finish(Option<Option<Entity>>),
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

impl NodeDispatchDriver for Stub<'_> {
    fn dom_and_event(&mut self) -> (&mut EcsDom, &mut DispatchEvent) {
        (&mut self.dom, &mut self.event)
    }

    fn publish_path(&mut self) {
        let path = self.event.composed_path.iter().map(|item| item.0);
        self.log.push(Step::Publish(path.collect()));
    }

    fn finish(&mut self, targets: Option<FinalTargets>) {
        self.log.push(Step::Finish(targets.map(|t| t.target)));
    }
}

fn no_listener(_: &mut EcsDom, _: &mut DispatchEvent, _: ListenerId) {
    unreachable!("no listener is called");
}

/// Dispatches `event` through the stub; the outcome, the log and the record.
fn dispatch(
    dom: EcsDom,
    event: DispatchEvent,
    active: Option<ActiveDocument>,
    listener: &mut Listener<'_>,
) -> (DispatchOutcome, Vec<Step>, DispatchEvent) {
    let related = event.related_endpoint();
    let mut stub = Stub {
        dom,
        event,
        log: Vec::new(),
        listener,
    };
    let outcome = dispatch_node_event(&mut stub, active, related);
    (outcome, stub.log, stub.event)
}

/// DOM §2.9 steps 7–10 on the record.
fn assert_finished(event: &DispatchEvent) {
    assert_eq!(event.phase, EventPhase::None);
    assert_eq!(event.current_target, None);
    assert!(event.composed_path.is_empty());
    assert!(!event.flags.propagation_stopped);
    assert!(!event.flags.immediate_propagation_stopped);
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

#[test]
fn the_steps_of_a_dispatch_have_one_order_and_either_outcome() {
    for (cancel, outcome) in [
        (true, DispatchOutcome::Canceled),
        (false, DispatchOutcome::NotCanceled),
    ] {
        let mut dom = EcsDom::new();
        let (parent, target) = (elem(&mut dom, "div"), elem(&mut dom, "div"));
        assert!(dom.append_child(parent, target));
        let [id] = listen(&mut dom, target, [false]);
        let event = DispatchEvent::new("x", target);
        let mut listener = |_: &mut EcsDom, event: &mut DispatchEvent, _: ListenerId| {
            event.flags.default_prevented = cancel;
            event.flags.propagation_stopped = true;
            event.flags.immediate_propagation_stopped = true;
        };
        let (got, log, event) = dispatch(dom, event, None, &mut listener);
        assert_eq!(got, outcome);
        assert_eq!(
            log,
            [
                Step::Publish(vec![target, parent]),
                Step::Enter(target, EventPhase::AtTarget),
                Step::Resolve(id),
                Step::Call(id),
                Step::Finish(Some(Some(target))),
            ]
        );
        assert_finished(&event);
    }
}

/// Step 6 is skipped when the target is the retargeted related target and not the
/// event's own; steps 7–10 and 13 are not.
#[test]
fn an_empty_path_only_finishes_the_event() {
    for canceled in [true, false] {
        let (mut dom, _, host, _, child) = setup_shadow_dom(elidex_ecs::ShadowRootMode::Open);
        listen(&mut dom, host, [false]);
        let mut event = DispatchEvent::new("x", host);
        event.related_target = Some(child);
        event.flags.default_prevented = canceled;
        event.flags.propagation_stopped = true;
        event.flags.immediate_propagation_stopped = true;
        let (outcome, log, event) = dispatch(dom, event, None, &mut no_listener);
        assert_eq!(outcome.is_canceled(), canceled);
        assert_eq!(outcome.is_not_canceled(), !canceled);
        assert_eq!(log, [Step::Finish(None)]);
        assert_eq!((event.target, event.related_target), (host, Some(child)));
        assert_finished(&event);
    }
}

#[test]
fn the_record_gets_its_routing_target_back_under_the_legacy_override() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let window = dom.create_window_root();
    let mut event = DispatchEvent::new("load", window);
    event.legacy_target_override = true;
    let active = ActiveDocument { document, window };
    let (_, log, event) = dispatch(dom, event, Some(active), &mut no_listener);
    assert_eq!(
        log,
        [
            Step::Publish(vec![window]),
            Step::Finish(Some(Some(document)))
        ]
    );
    assert_eq!(event.target, window);
}

/// Step 11 on the record: the last adjusted related target, or null.
#[test]
fn the_record_ends_with_the_final_related_target() {
    for from_inside in [false, true] {
        let (mut dom, root, host, _, child) = setup_shadow_dom(elidex_ecs::ShadowRootMode::Open);
        let light = elem(&mut dom, "p");
        assert!(dom.append_child(root, light));
        let (target, related, expected) = if from_inside {
            (child, light, None)
        } else {
            (light, child, Some(host))
        };
        let mut event = DispatchEvent::new_composed("x", target);
        event.related_target = Some(related);
        event.composed = !from_inside;
        let (_, log, event) = dispatch(dom, event, None, &mut no_listener);
        let seen = (!from_inside).then_some(target);
        assert_eq!(log.last(), Some(&Step::Finish(Some(seen))));
        assert_eq!((event.target, event.related_target), (target, expected));
    }
}
