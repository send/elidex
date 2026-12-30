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
    senders: Arc<()>,
}

impl Default for WindowInbox {
    fn default() -> Self {
        Self {
            id: NavigableId::fresh(),
            mailbox: Arc::default(),
            senders: Arc::default(),
        }
    }
}

impl WindowInbox {
    pub(super) fn register(&self, entity: Entity, parent: &mut PipelineResult) -> WindowRoutes {
        // The receiver runs on one thread. Taking the prefix under the
        // sender lock orders the local post after every accepted child send.
        // A later sender cannot reach the VM until the local enqueue finishes.
        let receiver = Arc::downgrade(&self.mailbox);
        let id = self.id.clone();
        let generation = parent.generation;
        parent.runtime.install_window_inbox(move |origin| {
            let Some(inbox) = receiver.upgrade() else {
                return Vec::new();
            };
            let batch = std::mem::take(&mut *inbox.lock().unwrap());
            batch
                .into_iter()
                .filter_map(|(target, msg)| target.matches(&id, generation, origin).then_some(msg))
                .collect()
        });
        let connected = parent.dom.iframe_connection_check(entity);
        let destination = DocumentTarget::Document {
            navigable: self.id.clone(),
            generation: parent.generation,
            expected_origin: parent.runtime.origin(),
        };
        let inbox = Arc::downgrade(&self.mailbox);
        let senders = Arc::downgrade(&self.senders);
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
                if senders.upgrade().is_some() && connected() {
                    accept_window_message(&mut mailbox, &parent_id, &destination, message);
                }
            }),
        }
    }

    pub(super) fn disconnect_all(&mut self) {
        // Revoke senders under the acceptance lock. Keep the receiver and
        // its accepted prefix intact until document teardown.
        let _mailbox = self.mailbox.lock().unwrap();
        self.senders = Arc::new(());
    }

    /// Whether a message waits for [`Self::deliver`].
    pub(in crate::content) fn has_mail(&self) -> bool {
        !self.mailbox.lock().unwrap().is_empty()
    }

    pub(in crate::content) fn take(&self) -> Vec<(DocumentTarget, WindowMessage)> {
        std::mem::take(&mut *self.mailbox.lock().unwrap())
    }

    pub(in crate::content) fn deliver(
        &self,
        pipeline: &mut PipelineResult,
        render: &mut crate::task_turn::TurnRender,
    ) {
        let mut accepted = false;
        for (target, msg) in self.take() {
            if self.permits(pipeline, &target, &msg) {
                pipeline.runtime.queue_window_message(
                    &msg.data,
                    &msg.origin.serialize(),
                    msg.target_origin,
                );
                accepted = true;
            }
        }
        if accepted {
            render.before_tasks(pipeline);
            pipeline.run_queued_tasks();
        }
    }

    pub(in crate::content) fn permits(
        &self,
        pipeline: &PipelineResult,
        target: &DocumentTarget,
        msg: &WindowMessage,
    ) -> bool {
        self.is_for(pipeline, target) && msg.target_origin.permits(&pipeline.runtime.origin())
    }

    /// Whether `target` names the document of `pipeline`, which this inbox belongs to.
    pub(in crate::content) fn is_for(
        &self,
        pipeline: &PipelineResult,
        target: &DocumentTarget,
    ) -> bool {
        target.matches(&self.id, pipeline.generation, &pipeline.runtime.origin())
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
    fn child_and_local_posts_follow_acceptance_order() {
        let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
        let entity = iframe_entity(&state);
        let inbox = WindowInbox::default();
        let p = &mut state.pipeline;
        let routes = inbox.register(entity, p);
        let origin = p.runtime.origin();
        let send = |data: &str| {
            (routes.send)(WindowMessage {
                target: routes.parent.clone(),
                target_origin: TargetOrigin::Any,
                origin: origin.clone(),
                data: data.into(),
            });
        };
        send("a");
        assert!(p
            .eval_script(
                "globalThis.order=''; onmessage=e=>{
            order+=e.data;
            if (e.data==='b') postMessage('c','*');
        }; postMessage('b','*')"
            )
            .outcome
            .is_ok());
        assert_eq!(p.runtime.eval_string("order"), "ab");
        send("d");
        let mut render = crate::task_turn::TurnRender::default();
        inbox.deliver(p, &mut render);
        assert!(!render.needs_render(p));
        assert_eq!(p.runtime.eval_string("order"), "abcd");
    }

    #[test]
    fn timer_post_keeps_its_place_before_a_later_child_send() {
        let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
        let entity = iframe_entity(&state);
        let inbox = WindowInbox::default();
        let p = &mut state.pipeline;
        let routes = inbox.register(entity, p);
        assert!(p
            .eval_script(
                "globalThis.order=''; onmessage=e=>{
            order+=e.data;
            if (e.data==='a') postMessage('b','*');
        }; setTimeout(()=>postMessage('a','*'),0)"
            )
            .outcome
            .is_ok());
        assert_eq!(p.drain_timers().len(), 1);
        assert_eq!(p.runtime.eval_string("order"), "a");
        (routes.send)(WindowMessage {
            target: routes.parent.clone(),
            target_origin: TargetOrigin::Any,
            origin: p.runtime.origin(),
            data: "c".into(),
        });
        let mut render = crate::task_turn::TurnRender::default();
        inbox.deliver(p, &mut render);
        assert!(!render.needs_render(p));
        assert_eq!(p.runtime.eval_string("order"), "abc");
    }

    #[test]
    fn closing_inbox_keeps_already_accepted_tasks() {
        let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
        let entity = iframe_entity(&state);
        let mut inbox = WindowInbox::default();
        let routes = inbox.register(entity, &mut state.pipeline);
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
        assert!(state
            .pipeline
            .eval_script(
                "globalThis.order=''; onmessage=e=>order+=e.data; postMessage('local','*')"
            )
            .outcome
            .is_ok());
        assert_eq!(state.pipeline.runtime.eval_string("order"), "messagelocal");
        assert!(inbox.take().is_empty());
    }

    #[test]
    fn window_receiver_acceptance_survives_disconnect_but_not_document_replacement() {
        let (mut state, _browser) = build_test_content_state_with_url("<iframe></iframe>", base());
        let entity = iframe_entity(&state);
        let inbox = WindowInbox::default();
        let routes = inbox.register(entity, &mut state.pipeline);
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
