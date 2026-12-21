//! HTML §9.3.3. The destination owns accepted tasks, independently of
//! the sending document's lifetime or its display-list channel.
use std::sync::{Arc, Mutex};

use elidex_ecs::Entity;
use elidex_script_session::{DocumentTarget, HostDriver, NavigableId, WindowMessage, WindowRoutes};

use crate::PipelineResult;

type Mailbox = Vec<(DocumentTarget, WindowMessage)>;

pub(in crate::content) struct WindowInbox {
    id: NavigableId,
    mailbox: Arc<Mutex<Mailbox>>,
}

impl Default for WindowInbox {
    fn default() -> Self {
        Self {
            id: NavigableId::fresh(),
            mailbox: Arc::default(),
        }
    }
}

impl WindowInbox {
    pub(super) fn register(&self, entity: Entity, parent: &PipelineResult) -> WindowRoutes {
        let connected = parent.dom.iframe_connection_check(entity);
        let destination = DocumentTarget::Document {
            navigable: self.id.clone(),
            generation: parent.generation,
            expected_origin: parent.runtime.origin(),
        };
        let inbox = Arc::downgrade(&self.mailbox);
        let parent_id = self.id.clone();
        let top = if parent.runtime.iframe_depth() == 0 {
            parent_id.clone()
        } else {
            NavigableId::fresh()
        };
        WindowRoutes {
            parent: parent_id.clone(),
            top,
            send: Arc::new(move |message| {
                let Some(inbox) = inbox.upgrade() else { return };
                let mut mailbox = inbox.lock().unwrap();
                if connected() {
                    accept_window_message(&mut mailbox, &parent_id, &destination, message);
                }
            }),
        }
    }

    pub(super) fn disconnect_all(&mut self) {
        // Retain tasks already accepted, but close the old destination to senders.
        self.mailbox = Arc::new(Mutex::new(self.take()));
    }

    pub(in crate::content) fn take(&self) -> Vec<(DocumentTarget, WindowMessage)> {
        std::mem::take(&mut *self.mailbox.lock().unwrap())
    }

    pub(in crate::content) fn permits(
        &self,
        pipeline: &PipelineResult,
        target: &DocumentTarget,
        msg: &WindowMessage,
    ) -> bool {
        let origin = pipeline.runtime.origin();
        target.matches(&self.id, pipeline.generation, &origin) && msg.target_origin.permits(&origin)
    }
}

fn accept_window_message(
    mailbox: &mut Mailbox,
    parent: &NavigableId,
    destination: &DocumentTarget,
    message: WindowMessage,
) {
    // #11-nested-iframe-top-message-delivery: only a direct parent has a route.
    if &message.target == parent {
        mailbox.push((destination.clone(), message));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::test_support::{base, build_test_content_state_with_url, iframe_entity};
    use elidex_script_session::TargetOrigin;

    #[test]
    fn closing_inbox_keeps_already_accepted_tasks() {
        let (state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
        let entity = iframe_entity(&state);
        let mut inbox = WindowInbox::default();
        let routes = inbox.register(entity, &state.pipeline);
        let send = || {
            (routes.send)(WindowMessage {
                target: routes.parent.clone(),
                target_origin: TargetOrigin::Any,
                origin: state.pipeline.runtime.origin(),
                data: "message".into(),
            });
        };
        send();
        inbox.disconnect_all();
        send();
        assert_eq!(inbox.take().len(), 1);
    }

    #[test]
    fn window_receiver_acceptance_survives_disconnect_but_not_document_replacement() {
        let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
        let entity = iframe_entity(&state);
        let inbox = WindowInbox::default();
        let routes = inbox.register(entity, &state.pipeline);
        let origin = state.pipeline.runtime.origin();
        let send = || {
            (routes.send)(WindowMessage {
                target: routes.parent.clone(),
                target_origin: TargetOrigin::Any,
                origin: origin.clone(),
                data: "accepted".into(),
            });
        };
        let parent = state.pipeline.dom.get_parent(entity).unwrap();
        send();
        assert!(state.pipeline.dom.remove_child(parent, entity));
        send();
        assert!(state.pipeline.dom.append_child(parent, entity));
        send();
        // No shell retirement or scan has taken place. Only the message
        // accepted while the original connection was current can survive.
        let tasks = inbox.take();
        assert_eq!(tasks.len(), 1);
        assert!(inbox.take().is_empty());
        let (target, msg) = &tasks[0];
        assert!(inbox.permits(&state.pipeline, target, msg));
        state.pipeline.generation = elidex_script_session::DocumentGeneration::fresh();
        assert!(!inbox.permits(&state.pipeline, target, msg));
    }
}
