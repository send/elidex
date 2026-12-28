//! User activation in the shell (HTML §6.4): which input activates which Windows, and
//! the consumption over the tree.
//!
//! The input handlers write the activation before they move focus or dispatch an event.
//! Nothing else does, so an event that a script makes activates nothing.
//!
//! The Windows of a tree are spread over Worlds and threads. The content thread has the
//! top document's Window and those of its in-process frames. A frame thread writes its
//! own Window for the input that it dispatches, and a message tells it of a consumption.

use std::time::Instant;

use elidex_ecs::Entity;
use elidex_script_session::HostDriver;

use super::iframe::{BrowserToIframe, IframeHandle};
use super::ContentState;
use crate::ipc::ModifierState;
use crate::shortcuts::browser_shortcut;
use crate::PipelineResult;

/// Whether an event that the shell dispatches is an *activation triggering input event*
/// (HTML §6.4.2). `key` is the DOM `key` value of a key event, and `reserved` says
/// whether the key is a shortcut that the browser reserves.
pub(crate) fn is_activation_triggering(event_type: &str, key: &str, reserved: bool) -> bool {
    match event_type {
        "mousedown" => true,
        "keydown" => key != "Escape" && !reserved,
        _ => false,
    }
}

/// [`is_activation_triggering`] for a key event of a content thread or a frame thread:
/// every [`browser_shortcut`] is reserved.
pub(super) fn key_activates(event_type: &str, key: &str, mods: ModifierState) -> bool {
    is_activation_triggering(event_type, key, browser_shortcut(key, mods).is_some())
}

/// The document that an input goes to.
#[derive(Clone, Copy, Debug)]
pub(super) enum InputDocument {
    Top,
    /// The document of the frame at this element.
    Frame(Entity),
}

/// The activation of this document's own Window. The Window exists once the initial
/// scripts have run, which is before any input.
impl PipelineResult {
    pub(crate) fn notify_user_activation(&mut self) {
        if let Some(window) = self.runtime.window_entity() {
            self.dom.notify_user_activation(window, Instant::now());
        }
    }

    pub(crate) fn has_transient_activation(&self) -> bool {
        self.runtime
            .window_entity()
            .is_some_and(|window| self.dom.has_transient_activation(window, Instant::now()))
    }

    pub(crate) fn has_sticky_activation(&self) -> bool {
        self.runtime
            .window_entity()
            .is_some_and(|window| self.dom.has_sticky_activation(window))
    }

    pub(crate) fn consume_user_activation(&mut self) {
        if let Some(window) = self.runtime.window_entity() {
            self.dom.consume_user_activation(window);
        }
    }
}

impl ContentState {
    /// The *activation notification* steps 2 to 5.3 (HTML §6.4.2) for an input to
    /// `source`, over the Windows of this thread: the document's own, its ancestors',
    /// and those of its descendants with the same origin.
    ///
    /// A frame thread needs no message: it writes for its own input, and its document
    /// is not same origin with its parent's.
    pub(super) fn notify_user_activation(&mut self, source: InputDocument) {
        self.pipeline.notify_user_activation();
        let origin = self.pipeline.runtime.origin();
        for (&element, entry) in self.iframes.iter_mut() {
            let IframeHandle::InProcess(frame) = &mut entry.handle else {
                continue;
            };
            let reached = match source {
                InputDocument::Top => frame.pipeline.runtime.origin() == origin,
                InputDocument::Frame(target) => element == target,
            };
            if reached {
                frame.pipeline.notify_user_activation();
            }
        }
    }

    /// *Consume user activation* (HTML §6.4.2) of every Window of the tree, whatever
    /// its origin.
    pub(super) fn consume_user_activation(&mut self) {
        self.pipeline.consume_user_activation();
        for (_, entry) in self.iframes.iter_mut() {
            match &mut entry.handle {
                IframeHandle::InProcess(frame) => frame.pipeline.consume_user_activation(),
                IframeHandle::OutOfProcess(oop) => {
                    let _ = oop.channel.send(BrowserToIframe::ConsumeUserActivation);
                }
            }
        }
    }
}
