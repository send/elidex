//! Delivery of a key event to one document (HTML §6.6.4, "When a key event is
//! to be routed in a top-level traversable").

use elidex_dom_api::focus::{current_focus, is_first_summary_of_details, key_event_target};
use elidex_ecs::{EcsDom, ElementNameQuery, Entity};
use elidex_form::FormControlState;
use elidex_plugin::{EventPayload, KeyboardEventInit, MouseEventInit};
use elidex_script_session::{DispatchEvent, HostDriver, ScriptContext};

use crate::PipelineResult;

/// What [`PipelineResult::dispatch_key_event`] did.
pub(crate) struct KeyDispatch {
    /// The element that had focus before the dispatch. Step 5.2 gives the key's
    /// handling to this focused area, so default actions act on it only.
    pub(crate) focused: Option<Entity>,
    pub(crate) answer: KeyAnswer,
    /// Whether the key is the page's, to scroll it: a `keydown` that the focused element does
    /// not use itself. Decided before the dispatch, so no listener changes whose key it is.
    pub(crate) for_page: bool,
    /// The click that the key fired. The key is then used: no other default action of it
    /// follows, also when the click was canceled.
    pub(crate) used: Option<KeyClick>,
}

/// What became of the event, and with it of the default actions of the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyAnswer {
    /// Dispatched and not canceled: the default actions follow.
    Dispatched,
    /// Not dispatched, because nothing had focus and nothing on the path listens: no script
    /// can see it. The default actions follow.
    NotHeard,
    /// `preventDefault()` was called: no default action follows.
    Canceled,
}

impl KeyAnswer {
    /// Whether a script could run.
    pub(crate) fn dispatched(self) -> bool {
        match self {
            Self::Dispatched | Self::Canceled => true,
            Self::NotHeard => false,
        }
    }

    /// Whether the default actions of the key follow.
    pub(crate) fn allows_defaults(self) -> bool {
        match self {
            Self::Dispatched | Self::NotHeard => true,
            Self::Canceled => false,
        }
    }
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
        let for_page = event_type == "keydown"
            && !focused.is_some_and(|element| uses_scroll_key(&self.dom, element, &key));
        let mut event = DispatchEvent::new_composed(event_type, target);
        event.payload = EventPayload::Keyboard(init);
        let answer = if focused.is_none() && !self.has_listener_for(&event) {
            KeyAnswer::NotHeard
        } else if self.dispatch_event(&mut event) {
            KeyAnswer::Canceled
        } else {
            KeyAnswer::Dispatched
        };
        let used = focused
            .filter(|_| event_type == "keydown" && answer.allows_defaults())
            .filter(|&target| elidex_form::key_fires_click(&self.dom, target, &key))
            .map(|target| {
                let mut click = DispatchEvent::new_composed("click", target);
                click.payload = EventPayload::Mouse(mouse);
                KeyClick {
                    target,
                    default_prevented: self.dispatch_during_turn(&mut click),
                }
            });
        KeyDispatch {
            focused,
            answer,
            for_page,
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

/// Whether `element`, which has focus, uses `key` itself if it is one of the keys that scroll
/// a page. `contenteditable` uses all of them, the `summary` of a `details` Space. A key in a
/// frame belongs to the document of the frame.
fn uses_scroll_key(dom: &EcsDom, element: Entity, key: &str) -> bool {
    if dom.is_contenteditable(element)
        || dom.matches_element_name(element, ElementNameQuery::Html("iframe"))
    {
        return true;
    }
    if let Ok(control) = dom.world().get::<&FormControlState>(element) {
        return elidex_form::control_uses_scroll_key(control.kind, key);
    }
    key == " " && is_first_summary_of_details(dom, element)
}
