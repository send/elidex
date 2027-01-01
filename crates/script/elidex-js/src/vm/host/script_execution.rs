//! The VM side of HTML §4.12.1.1, execute the script element.
use elidex_ecs::{EcsDom, Entity};
use elidex_script_element::ScriptHost;

use super::super::{value::NativeContext, VmInner};
use super::pending_tasks::PendingTask;

impl ScriptHost for VmInner {
    fn dom(&mut self) -> &mut EcsDom {
        // Binding check: git grep -A3 "fn live(" -- crates/dom/elidex-script-element/src/loading.rs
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

    fn url_environment(&self) -> elidex_ecs::UrlEnvironment {
        self.url_environment()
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
    pub(crate) fn queue_frame_load(&mut self, task: elidex_script_element::loading::FrameLoad) {
        self.queue_task(PendingTask::FrameLoad(task));
    }

    pub(crate) fn script_checkpoint(&mut self) {
        if self.execution_context_stack_is_empty() {
            self.drain_microtasks();
            self.flush_ce_reactions();
        }
    }
}

impl elidex_script_element::loading::DocumentHost for VmInner {
    fn bound_document(&self) -> Option<Entity> {
        self.host_data.as_deref()?.document_entity_opt()
    }

    fn window(&self) -> Option<Entity> {
        self.host_data.as_deref()?.window_entity()
    }

    fn allows_scripts(&self) -> bool {
        self.host_data
            .as_deref()
            .is_some_and(super::super::host_data::HostData::scripts_allowed)
    }

    fn checkpoint(&mut self) {
        self.script_checkpoint();
    }

    fn queue_content_loaded(&mut self, doc: Entity) {
        self.queue_task(PendingTask::ContentLoaded(doc));
    }

    fn queue_parser_result(&mut self, doc: Entity, element: Entity) {
        self.queue_task(PendingTask::ParserResult(doc, element));
    }

    fn queue_load(&mut self, doc: Entity) {
        self.queue_task(PendingTask::LoadDocument(doc));
    }

    fn fire_content_loaded(&mut self, doc: Entity) {
        let sid = self.strings.intern("DOMContentLoaded");
        let _ = super::event_target_dispatch::dispatch_simple_event(
            &mut NativeContext::new_call(self),
            doc,
            sid,
            true,
            false,
        );
    }

    fn fire_window_load(&mut self, window: Entity, pageshow: bool) {
        super::event_target_dispatch::dispatch_window_load_event(
            &mut NativeContext::new_call(self),
            window,
            pageshow,
        );
    }
}
