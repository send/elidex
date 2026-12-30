//! Delivery of a key event to one document (HTML §6.6.4, "When a key event is
//! to be routed in a top-level traversable").

use elidex_dom_api::focus::{current_focus, key_event_target};
use elidex_ecs::Entity;
use elidex_plugin::{EventPayload, KeyboardEventInit, MouseEventInit};
use elidex_script_session::{DispatchEvent, HostDriver, ScriptContext};

use crate::PipelineResult;

/// What [`PipelineResult::dispatch_key_event`] did.
pub(crate) struct KeyDispatch {
    /// The element that had focus before the dispatch. Step 5.2 gives the key's
    /// handling to this focused area, so default actions act on it only.
    pub(crate) focused: Option<Entity>,
    /// Whether the event was dispatched. It is not when nothing had focus and
    /// nothing on the path listens: no script can see it.
    pub(crate) dispatched: bool,
    /// Whether `preventDefault()` was called.
    pub(crate) default_prevented: bool,
    /// The click that the key fired. The key is then used: no other default action of it
    /// follows, also when the click was canceled.
    pub(crate) used: Option<KeyClick>,
}

/// A `click` that a key fired, after its dispatch.
pub(crate) struct KeyClick {
    pub(crate) target: Entity,
    /// Whether `preventDefault()` was called on the click.
    pub(crate) default_prevented: bool,
}

impl PipelineResult {
    /// Dispatch a key event at this document's key event target (step 5.1), and then the
    /// `click` that is the default action of a `keydown` on a link or a button (UI Events
    /// §3.5.6.1). The click goes to the element that had focus before the dispatch.
    pub(crate) fn dispatch_key_event(
        &mut self,
        event_type: &str,
        init: KeyboardEventInit,
    ) -> KeyDispatch {
        let mouse = MouseEventInit {
            alt_key: init.alt_key,
            ctrl_key: init.ctrl_key,
            meta_key: init.meta_key,
            shift_key: init.shift_key,
            ..Default::default()
        };
        let key = init.key.clone();
        let focused = current_focus(&self.dom, self.document);
        let target = key_event_target(&self.dom, self.document);
        let mut event = DispatchEvent::new_composed(event_type, target);
        event.payload = EventPayload::Keyboard(init);
        let dispatched = focused.is_some() || self.has_listener_for(&event);
        let default_prevented = dispatched && self.dispatch_event(&mut event);
        let used = focused
            .filter(|_| event_type == "keydown" && !default_prevented)
            .filter(|&target| elidex_form::key_fires_click(&self.dom, target, &key))
            .map(|target| {
                let mut click = DispatchEvent::new_composed("click", target);
                click.payload = EventPayload::Mouse(mouse);
                KeyClick {
                    target,
                    default_prevented: self.dispatch_event(&mut click),
                }
            });
        KeyDispatch {
            focused,
            dispatched,
            default_prevented,
            used,
        }
    }

    /// Whether dispatching `event` would reach a listener.
    #[allow(unsafe_code)]
    fn has_listener_for(&mut self, event: &DispatchEvent) -> bool {
        // The engine knows the active document only while bound.
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event`: the `with_bound` unaliased contract.
        let active = unsafe {
            self.runtime
                .with_bound(&mut ctx, |engine, _| engine.active_document())
        };
        elidex_script_session::has_listener_on_path(&self.dom, event, active)
    }
}
