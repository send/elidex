//! Test-only fixtures for the event-dispatch unit tests: the `RecordingEngine`
//! mock [`ScriptEngine`] and the DOM fixture helpers.

use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::EventPhase;

use super::DispatchEvent;
use crate::engine::{EvalResult, ScriptContext, ScriptEngine};
use crate::event_listener::{EventListeners, ListenerId};
use crate::outcome::ScriptFailure;

/// One `call_listener` observation:
/// `(listener_id, current_target, event.phase, event.target, event.composed_path)`.
pub(super) type RecordedCall = (ListenerId, Entity, EventPhase, Entity, Vec<Entity>);

/// A listener callback installed on the [`RecordingEngine`]: receives the
/// listener id, the current target and the event, and may mutate the event
/// (flags, etc.) the way a real engine's listener call would.
pub(super) type ListenerCallback<'a> = dyn FnMut(ListenerId, Entity, &mut DispatchEvent) + 'a;

/// A mock [`ScriptEngine`] that records every listener call.
///
/// Every listener call is pushed to `calls` and then forwarded to the optional
/// callback. Everything else is a no-op or the trait default
/// (`bound_dom_mut` stays `None`, so dispatch uses `ctx.dom`).
#[derive(Default)]
pub(super) struct RecordingEngine<'a> {
    pub(super) calls: Vec<RecordedCall>,
    pub(super) removed: Vec<ListenerId>,
    callback: Option<&'a mut ListenerCallback<'a>>,
}

impl<'a> RecordingEngine<'a> {
    /// A recording engine whose listener calls also run `callback`.
    pub(super) fn with_callback(callback: &'a mut ListenerCallback<'a>) -> Self {
        Self {
            calls: Vec::new(),
            removed: Vec::new(),
            callback: Some(callback),
        }
    }
}

impl ScriptEngine for RecordingEngine<'_> {
    fn eval(&mut self, _source: &str, _ctx: &mut ScriptContext<'_>) -> EvalResult {
        EvalResult {
            outcome: Ok(()),
            error: None,
        }
    }

    fn call_listener(
        &mut self,
        listener_id: ListenerId,
        event: &mut DispatchEvent,
        current_target: Entity,
        _passive: bool,
        _is_handler: bool,
        _ctx: &mut ScriptContext<'_>,
    ) -> Result<(), ScriptFailure> {
        self.calls.push((
            listener_id,
            current_target,
            event.phase,
            event.target,
            event.composed_path.iter().map(|item| item.0).collect(),
        ));
        if let Some(callback) = self.callback.as_mut() {
            callback(listener_id, current_target, event);
        }
        Ok(())
    }

    fn remove_listener(&mut self, listener_id: ListenerId) {
        self.removed.push(listener_id);
    }

    fn run_microtasks(&mut self, _ctx: &mut ScriptContext<'_>) {}

    fn drain_reactions(&mut self, _ctx: &mut ScriptContext<'_>) {}

    fn drain_timers(&mut self, _ctx: &mut ScriptContext<'_>) -> Vec<EvalResult> {
        Vec::new()
    }
}

pub(super) fn elem(dom: &mut EcsDom, tag: &str) -> Entity {
    dom.create_element_ownerless_fixture(tag, Attributes::default())
}

/// Setup a shadow DOM: root > host > shadow root > shadow child.
#[allow(unused_must_use)] // Test setup calls dom.append_child() etc. without checking return values
pub(super) fn setup_shadow_dom(
    mode: elidex_ecs::ShadowRootMode,
) -> (EcsDom, Entity, Entity, Entity, Entity) {
    let mut dom = EcsDom::new();
    let root = elem(&mut dom, "div");
    let host = elem(&mut dom, "div");
    dom.append_child(root, host);
    let sr = dom.attach_shadow(host, mode).unwrap();
    let shadow_child = elem(&mut dom, "span");
    dom.append_child(sr, shadow_child);
    (dom, root, host, sr, shadow_child)
}

/// Add an event listener to an entity, creating or extending its `EventListeners` component.
pub(super) fn add_listener(
    dom: &mut EcsDom,
    entity: Entity,
    event_type: &str,
    capture: bool,
) -> ListenerId {
    let mut listeners = dom
        .world()
        .get::<&EventListeners>(entity)
        .ok()
        .map(|l| (*l).clone())
        .unwrap_or_default();
    let id = listeners.add(event_type, capture);
    dom.world_mut().insert_one(entity, listeners).unwrap();
    id
}

pub(super) fn invocation_targets(
    dom: &EcsDom,
    event: &DispatchEvent,
    active: Option<crate::ActiveDocument>,
) -> Vec<Entity> {
    super::build_propagation_path(dom, event, active, None)
        .iter()
        .map(|i| i.invocation)
        .collect()
}
