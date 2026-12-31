//! The VM side of HTML §4.12.1.1, execute the script element.
use elidex_ecs::{DocumentLoading, EcsDom, Entity};
use elidex_script_element::ScriptHost;

use super::super::{value::NativeContext, VmInner};
use super::pending_tasks::PendingTask;

impl ScriptHost for VmInner {
    fn dom(&mut self) -> &mut EcsDom {
        // Binding check: git grep -A10 "pub fn run_parser_scripts" -- crates/script/elidex-js/src/engine.rs
        self.host_data
            .as_deref_mut()
            .expect("bound script host")
            .dom()
    }

    fn run_classic(&mut self, script: elidex_script_element::ClassicScript<'_>) {
        // HTML §8.1.4.4, run a classic script and clean up after running script.
        if let Err(error) = self.evaluate_classic_script(script.source, script.muted_errors) {
            self.push_temp_root(error.thrown_value())
                .report_exception("JS Script Error", &error);
        }
        if self.execution_context_stack_is_empty() {
            self.drain_microtasks();
        }
    }

    fn script_origin(&self) -> elidex_plugin::SecurityOrigin {
        self.document_origin()
    }

    fn base_url(&self) -> url::Url {
        self.api_base_url()
    }

    fn fetch_script(&mut self, element: Entity, request: elidex_net::Request) {
        let id = self.submission_client().fetch_script(request);
        self.pending_fetches
            .insert(id, super::fetch::FetchDestination::Script(element));
    }

    fn queue_error(&mut self, element: Entity) {
        self.queue_task(PendingTask::ScriptError(element));
    }

    fn fire(&mut self, element: Entity, event: &'static str) {
        let name = self.strings.intern(event);
        let mut ctx = NativeContext::new_call(self);
        let _ = super::event_target_dispatch::dispatch_simple_event(
            &mut ctx, element, name, false, false,
        );
    }
}

impl VmInner {
    fn live_document(&mut self, doc: Entity) -> bool {
        self.host_data
            .as_deref()
            .and_then(super::super::host_data::HostData::document_entity_opt)
            == Some(doc)
            && self.dom().contains(doc)
            && !self.dom().is_destroyed(doc)
    }

    pub(crate) fn script_checkpoint(&mut self) {
        if self.execution_context_stack_is_empty() {
            self.drain_microtasks();
            self.flush_ce_reactions();
        }
    }

    pub(crate) fn finish_parsing(&mut self, doc: Entity) {
        if self.live_document(doc)
            && self
                .dom()
                .advance_document_loading(doc, DocumentLoading::Waiting)
        {
            self.queue_task(PendingTask::ContentLoaded(doc));
            self.check_load(doc);
        }
    }

    pub(super) fn check_load(&mut self, doc: Entity) {
        if self.live_document(doc) && elidex_script_element::queue_load_if_ready(self.dom(), doc) {
            self.queue_task(PendingTask::LoadDocument(doc));
        }
    }

    pub(super) fn fire_content_loaded(&mut self, doc: Entity) {
        if self.live_document(doc)
            && matches!(
                self.dom().document_loading(doc),
                Some(DocumentLoading::Waiting | DocumentLoading::LoadQueued)
            )
        {
            let sid = self.strings.intern("DOMContentLoaded");
            let _ = super::event_target_dispatch::dispatch_simple_event(
                &mut NativeContext::new_call(self),
                doc,
                sid,
                true,
                false,
            );
        }
    }

    fn live_window(&mut self, doc: Entity) -> Option<Entity> {
        if !self.live_document(doc) {
            return None;
        }
        let window = self.host_data.as_deref()?.window_entity()?;
        self.dom().contains(window).then_some(window)
    }

    pub(super) fn finish_document_load(&mut self, doc: Entity) {
        if !self.live_document(doc)
            || !self
                .dom()
                .advance_document_loading(doc, DocumentLoading::Notifying)
        {
            return;
        }
        self.fire(doc, "readystatechange");
        self.script_checkpoint();
        let Some(window) = self.live_window(doc) else {
            return;
        };
        super::event_target_dispatch::dispatch_window_load_event(
            &mut NativeContext::new_call(self),
            window,
            false,
        );
        self.script_checkpoint();
        if self.live_window(doc) != Some(window)
            || !self
                .dom()
                .advance_document_loading(doc, DocumentLoading::Showing)
        {
            return;
        }
        super::event_target_dispatch::dispatch_window_load_event(
            &mut NativeContext::new_call(self),
            window,
            true,
        );
        self.script_checkpoint();
        if self.live_window(doc) == Some(window) {
            let _ = self
                .dom()
                .advance_document_loading(doc, DocumentLoading::Finished);
        }
    }
}
